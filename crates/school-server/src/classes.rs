use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
};
use school_core::{
    domain::{Book, Branch, Class, ClassStatus, Grade},
    storage::{PutSource, Storage},
};
use serde::Deserialize;
use sqlx::{SqliteConnection, query, query_as, query_scalar};
use uuid::Uuid;

use crate::{Json, Result, Studio, Value, bad, blocking, conflict, json, nonempty};

pub async fn load(db: &mut SqliteConnection, id: u32) -> Result<Class> {
    Ok(query_as("SELECT * FROM classes WHERE id=?")
        .bind(id)
        .fetch_one(db)
        .await?)
}

#[derive(sqlx::FromRow, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    done: u32,
    active: u32,
    queued: u32,
    in_review: u32,
    changes_requested: u32,
    failed: u32,
}

#[derive(sqlx::FromRow, serde::Serialize)]
struct Summary {
    #[sqlx(flatten)]
    #[serde(flatten)]
    class: Class,
    #[sqlx(flatten)]
    counts: Counts,
}

pub async fn school(State(app): State<Studio>) -> Result<Json<Value>> {
    let mut tx = app.db.begin().await?;
    let grades: Vec<Grade> = query_as("SELECT * FROM grades ORDER BY id")
        .fetch_all(&mut *tx)
        .await?;
    let branches: Vec<Branch> = query_as("SELECT * FROM branches ORDER BY id")
        .fetch_all(&mut *tx)
        .await?;
    let classes: Vec<Summary> = query_as(
        "SELECT c.*, count(i.id) FILTER (WHERE i.status='done') done,
         count(i.id) FILTER (WHERE i.status='active') active,
         count(i.id) FILTER (WHERE i.status='queued') queued,
         count(i.id) FILTER (WHERE i.status='in_review') in_review,
         count(i.id) FILTER (WHERE i.status='changes_requested') changes_requested,
         count(i.id) FILTER (WHERE i.status='failed') failed
         FROM classes c LEFT JOIN class_items i ON i.plan_id=(
            SELECT id FROM plans WHERE class_id=c.id ORDER BY version DESC LIMIT 1)
         GROUP BY c.id ORDER BY c.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut tree = vec![];
    for grade in grades {
        let mut children = vec![];
        for branch in branches.iter().filter(|b| b.grade_id == grade.id) {
            let mut node = json!(branch);
            node["classes"] = json!(
                classes
                    .iter()
                    .filter(|c| c.class.branch_id == branch.id)
                    .collect::<Vec<_>>()
            );
            children.push(node);
        }
        let mut node = json!(grade);
        node["branches"] = json!(children);
        tree.push(node);
    }
    Ok(Json(json!({"grades":tree})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewClass {
    branch_id: u32,
    subject_name_ar: String,
    subject_name_en: String,
    language: String,
    color: String,
}

pub async fn create(
    State(app): State<Studio>,
    Json(input): Json<NewClass>,
) -> Result<(StatusCode, Json<Class>)> {
    let class = query_as(
        "INSERT INTO classes (branch_id,subject_name_ar,subject_name_en,language,color)
        VALUES (?,?,?,?,?) RETURNING *",
    )
    .bind(input.branch_id)
    .bind(nonempty(&input.subject_name_ar)?)
    .bind(nonempty(&input.subject_name_en)?)
    .bind(nonempty(&input.language)?)
    .bind(nonempty(&input.color)?)
    .fetch_one(&app.db)
    .await?;
    Ok((StatusCode::CREATED, Json(class)))
}

pub async fn get(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<Class>> {
    let mut db = app.db.acquire().await?;
    Ok(Json(load(&mut db, id).await?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Patch {
    subject_name_ar: Option<String>,
    subject_name_en: Option<String>,
    status: Option<ClassStatus>,
}

pub async fn edit(
    State(app): State<Studio>,
    Path(id): Path<u32>,
    Json(input): Json<Patch>,
) -> Result<Json<Class>> {
    let mut tx = app.write().await?;
    let class = load(&mut tx, id).await?;
    let status = input.status.unwrap_or(class.status);
    if status != class.status
        && !matches!(
            (class.status, status),
            (ClassStatus::Running, ClassStatus::Paused)
                | (ClassStatus::Paused, ClassStatus::Running)
        )
    {
        return Err(conflict(
            "Only running classes can pause and only paused classes can resume",
        ));
    }
    let result = query_as(
        "UPDATE classes SET subject_name_ar=?,subject_name_en=?,status=? WHERE id=? RETURNING *",
    )
    .bind(nonempty(
        input
            .subject_name_ar
            .as_deref()
            .unwrap_or(&class.subject_name_ar),
    )?)
    .bind(nonempty(
        input
            .subject_name_en
            .as_deref()
            .unwrap_or(&class.subject_name_en),
    )?)
    .bind(status)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(result))
}

pub async fn delete(State(app): State<Studio>, Path(id): Path<u32>) -> Result<StatusCode> {
    let mut tx = app.write().await?;
    if load(&mut tx, id).await?.status == ClassStatus::Running {
        return Err(conflict("Pause the class before deleting it"));
    }
    if query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM active_items_by_class WHERE class_id=?)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?
    {
        return Err(conflict(
            "Wait for the active item to finish before deleting the class",
        ));
    }
    query("DELETE FROM classes WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn books(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<Vec<Book>>> {
    let mut db = app.db.acquire().await?;
    load(&mut db, id).await?;
    Ok(Json(
        query_as(
            "SELECT b.*, j.status ingest_status FROM books b JOIN ingest_jobs j ON j.book_id=b.id
        WHERE b.class_id=? ORDER BY b.id",
        )
        .bind(id)
        .fetch_all(&mut *db)
        .await?,
    ))
}

pub async fn upload(
    State(app): State<Studio>,
    Path(id): Path<u32>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Book>)> {
    let malformed = |_| bad("Invalid multipart upload");
    let mut pdf = None;
    let mut title = None;
    while let Some(field) = multipart.next_field().await.map_err(malformed)? {
        match field.name() {
            Some("title") => title = Some(field.text().await.map_err(malformed)?),
            Some("file" | "book") if pdf.is_none() => {
                let name = field
                    .file_name()
                    .unwrap_or("Book.pdf")
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap()
                    .to_owned();
                pdf = Some((name, field.bytes().await.map_err(malformed)?));
            }
            _ => return Err(bad("Supply one PDF file and an optional title")),
        }
    }
    let (name, bytes) = pdf.ok_or_else(|| bad("Missing PDF file"))?;
    let title = title.unwrap_or(name);
    let title = nonempty(&title)?;
    // Read the page count for coverage. Extraction runs after the upload commits.
    let (bytes, count) = blocking(move || {
        let doc = lopdf::Document::load_mem(&bytes).map_err(|_| bad("Invalid PDF"))?;
        let count = doc.get_pages().len();
        if count == 0 || doc.is_encrypted() {
            return Err(bad("Expected a readable PDF with pages"));
        }
        Ok((bytes, count as u32))
    })
    .await?;
    let key = format!("books/{id}/{}.pdf", Uuid::new_v4());
    let mut tx = app.write().await?;
    if load(&mut tx, id).await?.status != ClassStatus::Draft {
        return Err(conflict("Books can only be added to a draft class"));
    }
    let book_id: u32 = query_scalar(
        "INSERT INTO books(class_id,title,storage_key,pages) VALUES(?,?,?,?) RETURNING id",
    )
    .bind(id)
    .bind(title)
    .bind(&key)
    .bind(count)
    .fetch_one(&mut *tx)
    .await?;
    query("INSERT INTO ingest_jobs(book_id) VALUES (?)")
        .bind(book_id)
        .execute(&mut *tx)
        .await?;
    let book = query_as("SELECT *, 'queued' ingest_status FROM books WHERE id=?")
        .bind(book_id)
        .fetch_one(&mut *tx)
        .await?;
    let storage = app.storage.clone();
    let path = key.clone();
    blocking(move || Ok(storage.put(&path, PutSource::Bytes(&bytes))?)).await?;
    if let Err(err) = tx.commit().await {
        let _ = app.storage.delete(&key);
        return Err(err.into());
    }
    app.events.emit("progress", id, None, "ingest", 0, "queued");
    app.ingest.notify_one();
    Ok((StatusCode::CREATED, Json(book)))
}
