use axum::extract::{Path, State};
use school_core::{
    domain::{Item, ItemStatus, ItemVersion, Job, Review, ReviewDecision, ReviewNoteInput},
    storage::Storage,
};
use serde::Deserialize;
use sqlx::{SqliteConnection, query, query_as, query_scalar};

use crate::{
    Json, Result, Studio, Value, bad, classes, conflict, json, nonempty, scheduler::Request,
};

pub(super) async fn load(db: &mut SqliteConnection, id: u32) -> Result<Item> {
    Ok(query_as("SELECT * FROM items WHERE id=?")
        .bind(id)
        .fetch_one(db)
        .await?)
}

pub(super) async fn owner(db: &mut SqliteConnection, id: u32) -> Result<u32> {
    Ok(query_scalar("SELECT class_id FROM class_items WHERE id=?")
        .bind(id)
        .fetch_one(db)
        .await?)
}

fn links(app: &Studio, keys: &[String]) -> Result<Vec<String>> {
    Ok(keys
        .iter()
        .map(|k| app.storage.url(k))
        .collect::<std::io::Result<_>>()?)
}

fn version_json(app: &Studio, version: &ItemVersion) -> Result<Value> {
    let mut value = json!(version);
    value["outputUrls"] = json!(links(app, &version.outputs)?);
    Ok(value)
}

pub async fn item(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<Value>> {
    let mut tx = app.db.begin().await?;
    let item = load(&mut tx, id).await?;
    let stages: Vec<Job> = query_as("SELECT * FROM jobs WHERE item_id=? ORDER BY id")
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
    let mut result = json!(item);
    result["classId"] = json!(owner(&mut tx, id).await?);
    result["stages"] = json!(stages);
    result["outputUrls"] = json!(links(&app, &item.outputs)?);
    result["currentVersion"] = Value::Null;
    result["script"] = Value::Null;
    result["criteriaCheck"] = Value::Null;
    if let Some(current) = item.current_version_id {
        let version: ItemVersion = query_as("SELECT * FROM item_versions WHERE id=?")
            .bind(current)
            .fetch_one(&mut *tx)
            .await?;
        result["currentVersion"] = version_json(&app, &version)?;
        for (field, filename) in [
            ("script", "/script.json"),
            ("criteriaCheck", "/criteria-check.json"),
        ] {
            if let Some(key) = version.outputs.iter().find(|k| k.ends_with(filename)) {
                let bytes = app.storage.get(key)?;
                result[field] =
                    serde_json::from_slice(&bytes).map_err(|_| conflict("Invalid stage JSON"))?;
            }
        }
    }
    Ok(Json(result))
}

pub async fn versions(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<Vec<Value>>> {
    let mut tx = app.db.begin().await?;
    load(&mut tx, id).await?;
    let versions: Vec<ItemVersion> =
        query_as("SELECT * FROM item_versions WHERE item_id=? ORDER BY version")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    let mut results = vec![];
    for version in versions {
        let mut reviews: Vec<Review> =
            query_as("SELECT * FROM reviews WHERE item_version_id=? ORDER BY id")
                .bind(version.id)
                .fetch_all(&mut *tx)
                .await?;
        for review in &mut reviews {
            review.notes = query_as("SELECT * FROM review_notes WHERE review_id=? ORDER BY id")
                .bind(review.id)
                .fetch_all(&mut *tx)
                .await?;
        }
        let mut result = version_json(&app, &version)?;
        result["reviews"] = json!(reviews);
        results.push(result);
    }
    Ok(Json(results))
}

pub async fn inbox(State(app): State<Studio>) -> Result<Json<Vec<Value>>> {
    let mut tx = app.db.begin().await?;
    let rows: Vec<(u32,u32)> = query_as("SELECT i.class_id,i.id FROM class_items i
        JOIN item_versions v ON v.id=i.current_version_id WHERE i.status='in_review' ORDER BY v.created_at,v.id")
        .fetch_all(&mut *tx).await?;
    let mut results = vec![];
    for (class, id) in rows {
        let class = classes::load(&mut tx, class).await?;
        let item = load(&mut tx, id).await?;
        let version: ItemVersion = query_as("SELECT * FROM item_versions WHERE id=?")
            .bind(item.current_version_id)
            .fetch_one(&mut *tx)
            .await?;
        results.push(json!({"item":item,"class":class,"version":version_json(&app,&version)?,"qaWarnings":version.qa.warnings}));
    }
    Ok(Json(results))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequest {
    version_id: Option<u32>,
    notes: Vec<ReviewNoteInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    version_id: Option<u32>,
}

pub async fn approve(
    State(app): State<Studio>,
    Path(id): Path<u32>,
    body: Option<Json<Approval>>,
) -> Result<Json<Item>> {
    decide(
        &app,
        id,
        body.and_then(|b| b.version_id),
        ReviewDecision::Approve,
        vec![],
    )
    .await
}

pub async fn request_changes(
    State(app): State<Studio>,
    Path(id): Path<u32>,
    Json(input): Json<ChangeRequest>,
) -> Result<Json<Item>> {
    if input.notes.is_empty() {
        return Err(bad("Include at least one note"));
    }
    for note in &input.notes {
        nonempty(&note.text)?;
        if let Some(section) = &note.section {
            nonempty(section)?;
        }
        if note
            .at_sec
            .is_some_and(|t| !t.is_finite() || t < 0.0 || note.section.is_some())
        {
            return Err(bad("Use a nonnegative time or a page section per note"));
        }
    }
    decide(
        &app,
        id,
        input.version_id,
        ReviewDecision::RequestChanges,
        input.notes,
    )
    .await
}

async fn decide(
    app: &Studio,
    id: u32,
    expected: Option<u32>,
    decision: ReviewDecision,
    notes: Vec<ReviewNoteInput>,
) -> Result<Json<Item>> {
    let mut tx = app.write().await?;
    let item = load(&mut tx, id).await?;
    let class = owner(&mut tx, id).await?;
    let version = item
        .current_version_id
        .ok_or_else(|| conflict("Item has no version"))?;
    if item.status != ItemStatus::InReview || expected.is_some_and(|v| v != version) {
        return Err(conflict("This version is not waiting for review"));
    }
    let review: u32 =
        query_scalar("INSERT INTO reviews(item_version_id,decision) VALUES(?,?) RETURNING id")
            .bind(version)
            .bind(decision)
            .fetch_one(&mut *tx)
            .await?;
    let status = match decision {
        ReviewDecision::Approve => {
            query("UPDATE items SET status='done', outputs_json=(SELECT outputs_json FROM item_versions WHERE id=?)
                WHERE id=?").bind(version).bind(id).execute(&mut *tx).await?;
            query(
                "UPDATE classes SET status='complete' WHERE id=? AND NOT EXISTS (
                SELECT 1 FROM class_items i JOIN plans p ON p.id=i.plan_id
                WHERE i.class_id=? AND p.status='approved' AND i.status!='done')",
            )
            .bind(class)
            .bind(class)
            .execute(&mut *tx)
            .await?;
            "done"
        }
        ReviewDecision::RequestChanges => {
            for note in notes {
                let note_id: u32 = query_scalar(
                    "INSERT INTO review_notes(review_id,text,at_sec,section,apply_to_all)
                    VALUES(?,?,?,?,?) RETURNING id",
                )
                .bind(review)
                .bind(note.text.trim())
                .bind(note.at_sec)
                .bind(note.section)
                .bind(note.apply_to_all)
                .fetch_one(&mut *tx)
                .await?;
                if note.apply_to_all {
                    // Keep the original text editable until feedback-triage is wired in Phase 6.
                    query(
                        "INSERT INTO criteria_proposals(review_note_id,proposed_text) VALUES(?,?)",
                    )
                    .bind(note_id)
                    .bind(note.text.trim())
                    .execute(&mut *tx)
                    .await?;
                }
            }
            query("UPDATE items SET status='changes_requested' WHERE id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            "changes_requested"
        }
    };
    let result = load(&mut tx, id).await?;
    tx.commit().await?;
    app.events
        .emit("review_decided", class, Some(id), "review", 100, status);
    if decision == ReviewDecision::RequestChanges && app.pipeline.is_some() {
        // Notes are already durable. A restart also picks up unfinished triage.
        let _guard = app.serial.lock().await;
        if let Err(e) = crate::runner::triage(app, class, id).await {
            eprintln!("Feedback triage for item {id} failed: {e:#}");
        }
    }
    Ok(Json(result))
}

pub async fn retry(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<Item>> {
    let mut tx = app.write().await?;
    if load(&mut tx, id).await?.status != ItemStatus::Failed {
        return Err(conflict("Only failed items can be retried"));
    }
    let class = owner(&mut tx, id).await?;
    let result = query_as("UPDATE items SET status='queued', error=NULL,started_at=NULL,finished_at=NULL,
        retry_priority=(SELECT coalesce(max(retry_priority),0)+1 FROM items) WHERE id=? RETURNING *")
        .bind(id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    app.events
        .emit("retry_queued", class, Some(id), "retry", 0, "queued");
    Ok(Json(result))
}

pub async fn run_next(State(app): State<Studio>, Path(class): Path<u32>) -> Result<Json<Item>> {
    app.manual(Request::Next(class)).await.map(Json)
}

pub async fn regenerate(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<Item>> {
    app.manual(Request::Revision(id)).await.map(Json)
}
