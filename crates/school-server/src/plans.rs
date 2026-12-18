use std::collections::{BTreeMap, HashMap};

use axum::extract::{Path, State};
use chrono::{Days, Local};
use school_core::domain::{
    BookRef, Class, ClassStatus, Coverage, CoverageReport, CurriculumPlan, Item, ItemKind,
    PageRange, Part, PlanStatus,
};
use serde::Deserialize;
use sqlx::{SqliteConnection, query, query_as, query_scalar, types::Json as SqlJson};

use crate::{Json, Result, Studio, bad, classes, conflict, nonempty, settings};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    chapters: Vec<Node<ChapterBody>>,
    #[serde(default)]
    skipped_ranges: Vec<PageRange>,
}
#[derive(Deserialize)]
struct Node<T> {
    id: Option<u32>,
    title: String,
    order: Option<u32>,
    #[serde(flatten)]
    body: T,
}
#[derive(Deserialize)]
struct ChapterBody {
    parts: Vec<Node<PartBody>>,
}
#[derive(Deserialize)]
struct PartBody {
    items: Vec<Node<ItemBody>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemBody {
    kind: ItemKind,
    goal: String,
    book_refs: Vec<BookRef>,
}

async fn latest(db: &mut SqliteConnection, class: u32) -> Result<CurriculumPlan> {
    Ok(
        query_as("SELECT * FROM plans WHERE class_id=? ORDER BY version DESC LIMIT 1")
            .bind(class)
            .fetch_one(db)
            .await?,
    )
}

#[derive(sqlx::FromRow)]
struct Child<T> {
    parent_id: u32,
    #[sqlx(flatten)]
    node: T,
}

async fn tree(db: &mut SqliteConnection, class: u32) -> Result<CurriculumPlan> {
    let mut plan = latest(db, class).await?;
    plan.skipped_ranges = query_as(
        "SELECT book_id,page_start,page_end FROM coverage
        WHERE plan_id=? AND skipped=1 ORDER BY book_id,page_start",
    )
    .bind(plan.id)
    .fetch_all(&mut *db)
    .await?;
    plan.chapters = query_as("SELECT * FROM chapters WHERE plan_id=? ORDER BY ord")
        .bind(plan.id)
        .fetch_all(&mut *db)
        .await?;
    let parts: Vec<Child<Part>> = query_as(
        "SELECT p.*, p.chapter_id parent_id FROM parts p
        JOIN chapters c ON c.id=p.chapter_id WHERE c.plan_id=? ORDER BY p.ord",
    )
    .bind(plan.id)
    .fetch_all(&mut *db)
    .await?;
    let items: Vec<Child<Item>> =
        query_as("SELECT *, part_id parent_id FROM class_items WHERE plan_id=? ORDER BY ord")
            .bind(plan.id)
            .fetch_all(&mut *db)
            .await?;
    let mut by_part = HashMap::<u32, Vec<Item>>::new();
    for child in items {
        by_part.entry(child.parent_id).or_default().push(child.node);
    }
    let mut by_chapter = HashMap::<u32, Vec<Part>>::new();
    for mut child in parts {
        child.node.items = by_part.remove(&child.node.id).unwrap_or_default();
        by_chapter
            .entry(child.parent_id)
            .or_default()
            .push(child.node);
    }
    for chapter in &mut plan.chapters {
        chapter.parts = by_chapter.remove(&chapter.id).unwrap_or_default();
    }
    Ok(plan)
}

pub async fn get(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<CurriculumPlan>> {
    let mut tx = app.db.begin().await?;
    Ok(Json(tree(&mut tx, id).await?))
}

async fn book_sizes(db: &mut SqliteConnection, class: u32) -> Result<BTreeMap<u32, Option<u32>>> {
    let rows: Vec<(u32, Option<u32>)> = query_as("SELECT id,pages FROM books WHERE class_id=?")
        .bind(class)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

fn check_range(books: &BTreeMap<u32, Option<u32>>, book: u32, start: u32, end: u32) -> Result<()> {
    let size = books
        .get(&book)
        .ok_or_else(|| bad("Book does not belong to this class"))?;
    if start == 0 || end < start || size.is_some_and(|pages| end > pages) {
        return Err(bad("Page range is outside the book"));
    }
    Ok(())
}

pub async fn save(
    State(app): State<Studio>,
    Path(id): Path<u32>,
    Json(input): Json<Draft>,
) -> Result<Json<CurriculumPlan>> {
    let mut tx = app.write().await?;
    insert(&mut tx, id, input, None).await?;
    let result = tree(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(result))
}

#[derive(Deserialize)]
pub struct QueuedEdit {
    id: u32,
    title: String,
    goal: String,
    kind: ItemKind,
}

// Only unstarted items may trade slots within a part. Keep references tied
// to their IDs and dates tied to their slots, even across a reorder.
pub async fn edit_queue(
    State(app): State<Studio>,
    Path(id): Path<u32>,
    Json(edits): Json<Vec<QueuedEdit>>,
) -> Result<Json<CurriculumPlan>> {
    let mut tx = app.write().await?;
    if !matches!(
        classes::load(&mut tx, id).await?.status,
        ClassStatus::Running | ClassStatus::Paused
    ) {
        return Err(conflict("Start the class before editing the queue"));
    }
    let plan = latest(&mut tx, id).await?;
    let slots: Vec<(u32, u32, u32, Option<String>)> = query_as(
        "SELECT id,part_id,ord,scheduled_for FROM class_items WHERE plan_id=? AND status='queued'
         AND started_at IS NULL AND current_version_id IS NULL
         ORDER BY chapter_ord,part_ord,ord",
    )
    .bind(plan.id)
    .fetch_all(&mut *tx)
    .await?;
    let mut parts: HashMap<_, _> = slots
        .iter()
        .map(|(item, part, ..)| (*item, *part))
        .collect();
    if slots.len() != edits.len()
        || slots
            .iter()
            .zip(&edits)
            .any(|((_, part, ..), edit)| parts.remove(&edit.id) != Some(*part))
    {
        return Err(conflict(
            "The queue has changed. Reopen the editor and try again.",
        ));
    }
    // Park ordinals outside the u32 domain to avoid UNIQUE(part_id, ord) collisions.
    query(
        "UPDATE items SET ord=ord+4294967296 WHERE id IN
           (SELECT id FROM class_items WHERE plan_id=? AND status='queued'
            AND started_at IS NULL AND current_version_id IS NULL)",
    )
    .bind(plan.id)
    .execute(&mut *tx)
    .await?;
    for ((_, _, ord, date), edit) in slots.into_iter().zip(edits) {
        query("UPDATE items SET ord=?,scheduled_for=?,title=?,goal=?,kind=? WHERE id=?")
            .bind(ord)
            .bind(date)
            .bind(nonempty(&edit.title)?)
            .bind(nonempty(&edit.goal)?)
            .bind(edit.kind)
            .bind(edit.id)
            .execute(&mut *tx)
            .await?;
    }
    let result = tree(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(result))
}

pub(super) async fn insert_planned(
    db: &mut SqliteConnection,
    planned: crate::planner::Planned,
) -> anyhow::Result<()> {
    let class = planned.plan.class_id;
    // Project onto the same editable fields as PUT. SQLite owns versions,
    // timestamps, statuses and all persistent identifiers.
    let draft = serde_json::from_value(serde_json::to_value(planned.plan)?)?;
    insert(db, class, draft, Some(planned.coverage))
        .await
        .map_err(|e| anyhow::anyhow!(e.1))
}

async fn insert(
    db: &mut SqliteConnection,
    id: u32,
    input: Draft,
    supplied: Option<Vec<Coverage>>,
) -> Result<()> {
    let mut remap = HashMap::new();
    if classes::load(db, id).await?.status != ClassStatus::Draft {
        return Err(conflict("An approved plan is frozen"));
    }
    let books = book_sizes(db, id).await?;
    let plan: u32 = query_scalar(
        "INSERT INTO plans(class_id,version)
        SELECT ?,coalesce(max(version),0)+1 FROM plans WHERE class_id=?
        RETURNING id",
    )
    .bind(id)
    .bind(id)
    .fetch_one(&mut *db)
    .await?;
    // A save is a new snapshot. Only server-assigned IDs may appear in the coverage map.
    let mut ranges = BTreeMap::<(u32, u32, u32, Vec<String>), Vec<u32>>::new();
    for (index, ch) in input.chapters.into_iter().enumerate() {
        let chapter: u32 =
            query_scalar("INSERT INTO chapters(plan_id,ord,title) VALUES(?,?,?) RETURNING id")
                .bind(plan)
                .bind(ch.order.unwrap_or(index as u32 + 1))
                .bind(nonempty(&ch.title)?)
                .fetch_one(&mut *db)
                .await?;
        for (index, p) in ch.body.parts.into_iter().enumerate() {
            let part: u32 =
                query_scalar("INSERT INTO parts(chapter_id,ord,title) VALUES(?,?,?) RETURNING id")
                    .bind(chapter)
                    .bind(p.order.unwrap_or(index as u32 + 1))
                    .bind(nonempty(&p.title)?)
                    .fetch_one(&mut *db)
                    .await?;
            for (index, item) in p.body.items.into_iter().enumerate() {
                if item.body.book_refs.is_empty() {
                    return Err(bad("Each item needs a book reference"));
                }
                let item_id: u32 = query_scalar(
                    "INSERT INTO items(part_id,ord,kind,title,goal,book_refs_json)
                    VALUES(?,?,?,?,?,?) RETURNING id",
                )
                .bind(part)
                .bind(item.order.unwrap_or(index as u32 + 1))
                .bind(item.body.kind)
                .bind(nonempty(&item.title)?)
                .bind(nonempty(&item.body.goal)?)
                .bind(SqlJson(&item.body.book_refs))
                .fetch_one(&mut *db)
                .await?;
                if supplied.is_some() {
                    let temp = item.id.ok_or_else(|| bad("Missing temporary item ID"))?;
                    if remap.insert(temp, item_id).is_some() {
                        return Err(bad("Duplicate temporary item ID"));
                    }
                }
                for r in item.body.book_refs {
                    check_range(&books, r.book_id, r.page_start, r.page_end)?;
                    if supplied.is_some() {
                        continue;
                    }
                    let ids = ranges
                        .entry((r.book_id, r.page_start, r.page_end, r.heading_path))
                        .or_default();
                    if ids.last() != Some(&item_id) {
                        ids.push(item_id);
                    }
                }
            }
        }
    }
    let rows = if let Some(mut rows) = supplied {
        // A planner row may describe a finer range than the item references.
        // Keep its original heading path, split boundaries and membership.
        for row in &mut rows {
            for id in &mut row.item_ids {
                *id = *remap
                    .get(id)
                    .ok_or_else(|| bad("Unknown temporary item ID"))?;
            }
        }
        rows
    } else {
        ranges
            .into_iter()
            .map(
                |((book_id, page_start, page_end, heading_path), item_ids)| Coverage {
                    plan_id: plan,
                    book_id,
                    page_start,
                    page_end,
                    heading_path,
                    item_ids,
                    skipped: false,
                },
            )
            .chain(input.skipped_ranges.into_iter().map(|r| Coverage {
                plan_id: plan,
                book_id: r.book_id,
                page_start: r.page_start,
                page_end: r.page_end,
                heading_path: vec![],
                item_ids: vec![],
                skipped: true,
            }))
            .collect()
    };
    for r in rows {
        check_range(&books, r.book_id, r.page_start, r.page_end)?;
        query("INSERT INTO coverage(plan_id,book_id,page_start,page_end,heading_path,item_ids_json,skipped)
            VALUES(?,?,?,?,?,?,?)")
        .bind(plan)
        .bind(r.book_id)
        .bind(r.page_start)
        .bind(r.page_end)
        .bind(SqlJson(r.heading_path))
        .bind(SqlJson(r.item_ids))
        .bind(r.skipped)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

async fn report(db: &mut SqliteConnection, plan: &CurriculumPlan) -> Result<CoverageReport> {
    let books = book_sizes(db, plan.class_id).await?;
    let coverage: Vec<Coverage> =
        query_as("SELECT * FROM coverage WHERE plan_id=? ORDER BY book_id,page_start,page_end")
            .bind(plan.id)
            .fetch_all(&mut *db)
            .await?;
    let mut uncovered = vec![];
    let mut unknown_books = vec![];
    // Sweep sorted inclusive intervals. Overlaps must not count toward an unrelated gap.
    for (&book_id, &size) in &books {
        let Some(last) = size else {
            unknown_books.push(book_id);
            continue;
        };
        let mut next = 1;
        for r in coverage
            .iter()
            .filter(|r| r.book_id == book_id && (r.skipped || !r.item_ids.is_empty()))
        {
            if r.page_start > next {
                uncovered.push(PageRange {
                    book_id,
                    page_start: next,
                    page_end: r.page_start - 1,
                });
            }
            next = next.max(r.page_end.saturating_add(1));
        }
        if next <= last {
            uncovered.push(PageRange {
                book_id,
                page_start: next,
                page_end: last,
            });
        }
    }
    let complete = !books.is_empty() && uncovered.is_empty() && unknown_books.is_empty();
    Ok(CoverageReport {
        coverage,
        uncovered,
        unknown_books,
        complete,
    })
}

pub async fn coverage(
    State(app): State<Studio>,
    Path(id): Path<u32>,
) -> Result<Json<CoverageReport>> {
    let mut tx = app.db.begin().await?;
    let plan = latest(&mut tx, id).await?;
    Ok(Json(report(&mut tx, &plan).await?))
}

pub async fn approve(
    State(app): State<Studio>,
    Path(id): Path<u32>,
) -> Result<Json<CurriculumPlan>> {
    let mut tx = app.write().await?;
    let plan = latest(&mut tx, id).await?;
    if plan.status != PlanStatus::Draft || !report(&mut tx, &plan).await?.complete {
        return Err(conflict(
            "Approval requires a draft with complete or explicitly skipped coverage",
        ));
    }
    let items: i64 = query_scalar("SELECT count(*) FROM class_items WHERE plan_id=?")
        .bind(plan.id)
        .fetch_one(&mut *tx)
        .await?;
    if items == 0 {
        return Err(conflict("The plan has no items"));
    }
    query("UPDATE plans SET status='approved',approved_at=CURRENT_TIMESTAMP WHERE id=?")
        .bind(plan.id)
        .execute(&mut *tx)
        .await?;
    query("UPDATE classes SET status='ready' WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let result = tree(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(result))
}

pub async fn start(State(app): State<Studio>, Path(id): Path<u32>) -> Result<Json<Class>> {
    let mut tx = app.write().await?;
    if classes::load(&mut tx, id).await?.status != ClassStatus::Ready {
        return Err(conflict("Approve the plan before starting the class"));
    }
    let plan = latest(&mut tx, id).await?;
    if plan.status != PlanStatus::Approved {
        return Err(conflict("Plan is not approved"));
    }
    let at = settings::nightly(&mut tx).await?;
    let now = Local::now();
    let first = u64::from(now.time() >= at);
    let items: Vec<u32> = query_scalar(
        "SELECT id FROM class_items WHERE plan_id=? AND status='queued'
        ORDER BY chapter_ord,part_ord,ord",
    )
    .bind(plan.id)
    .fetch_all(&mut *tx)
    .await?;
    for (offset, item) in items.into_iter().enumerate() {
        let day = now
            .date_naive()
            .checked_add_days(Days::new(first + offset as u64))
            .ok_or_else(|| bad("Schedule exceeds date range"))?;
        query("UPDATE items SET scheduled_for=? WHERE id=?")
            .bind(day.and_time(at).to_string())
            .bind(item)
            .execute(&mut *tx)
            .await?;
    }
    let class = query_as(
        "UPDATE classes SET status='running',started_at=CURRENT_TIMESTAMP WHERE id=? RETURNING *",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    app.events
        .emit("class_started", id, None, "schedule", 100, "running");
    Ok(Json(class))
}
