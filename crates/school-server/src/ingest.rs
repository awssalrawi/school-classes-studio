//! One local consumer of the durable upload queue. No transaction is held
//! while Poppler or the curriculum planner is running.
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use school_core::{
    domain::{BookStructure, Branch, Class, ClassStatus, Grade},
    ingest::extract,
    storage::{LocalStorage, PutSource, Storage},
};
use serde_json::json;
use sqlx::{SqliteConnection, query, query_as, query_scalar, types::Json};
use tokio::task::{JoinHandle, spawn_blocking};

use crate::{Studio, planner, plans};

impl Studio {
    /// Start once, after binding the server's listening socket.
    pub fn start_ingest(&self, root: PathBuf, claude: PathBuf) -> JoinHandle<()> {
        let app = self.clone();
        tokio::spawn(async move {
            loop {
                match next(&app, &root, &claude).await {
                    Ok(true) => continue,
                    Ok(false) => app.ingest.notified().await,
                    Err(e) => {
                        eprintln!("Ingest queue error: {e:#}");
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    }
                }
            }
        })
    }
}

#[derive(sqlx::FromRow, PartialEq, serde::Serialize)]
struct Source {
    id: u32,
    title: String,
    #[serde(skip)]
    storage_key: String,
    pages: u32,
}

async fn sources(db: &mut SqliteConnection, id: u32) -> Result<Vec<Source>> {
    Ok(
        query_as("SELECT id,title,storage_key,pages FROM books WHERE class_id=? ORDER BY id")
            .bind(id)
            .fetch_all(db)
            .await?,
    )
}

async fn version(db: &mut SqliteConnection, id: u32) -> Result<u32> {
    Ok(
        query_scalar("SELECT coalesce(max(version),0) FROM plans WHERE class_id=?")
            .bind(id)
            .fetch_one(db)
            .await?,
    )
}

async fn next(app: &Studio, root: &Path, claude: &Path) -> Result<bool> {
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    // Also recover a job interrupted by a server restart.
    let class: Option<Class> = query_as(
        "SELECT c.* FROM ingest_jobs j JOIN books b ON b.id=j.book_id
        JOIN classes c ON c.id=b.class_id WHERE j.status IN ('queued','active')
        ORDER BY j.created_at,j.book_id LIMIT 1",
    )
    .fetch_optional(&mut *tx)
    .await?;
    let Some(class) = class else { return Ok(false) };
    let id = class.id;
    let books = sources(&mut tx, id).await?;
    let previous = version(&mut tx, id).await?;
    query(
        "UPDATE ingest_jobs SET status='active' WHERE status<>'done'
        AND book_id IN (SELECT id FROM books WHERE class_id=?)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    app.events
        .emit("progress", id, None, "ingest", 10, "active");
    if let Err(error) = run(app, root, claude, class, books, previous).await {
        eprintln!("Book ingest failed for class {id}: {error:#}");
        finish(&mut *app.db.acquire().await?, id, "failed").await?;
        app.events
            .emit("ingest_failed", id, None, "ingest", 100, "failed");
    }
    Ok(true)
}

async fn finish(db: &mut SqliteConnection, id: u32, status: &str) -> Result<()> {
    query(
        "UPDATE ingest_jobs SET status=? WHERE status='active'
        AND book_id IN (SELECT id FROM books WHERE class_id=?)",
    )
    .bind(status)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

async fn run(
    app: &Studio,
    root: &Path,
    claude: &Path,
    class: Class,
    books: Vec<Source>,
    previous: u32,
) -> Result<()> {
    ensure!(
        class.status == ClassStatus::Draft,
        "Class is no longer a draft"
    );
    let id = class.id;
    let branch: Branch = query_as("SELECT * FROM branches WHERE id=?")
        .bind(class.branch_id)
        .fetch_one(&app.db)
        .await?;
    let grade: Grade = query_as("SELECT * FROM grades WHERE id=?")
        .bind(branch.grade_id)
        .fetch_one(&app.db)
        .await?;
    let mut info = serde_json::to_value(&class)?;
    info["classId"] = json!(id);
    info["branch"] = json!(branch);
    info["grade"] = json!(grade);
    info["books"] = json!(&books);
    let scratch = root.join("data/work");
    fs::create_dir_all(&scratch)?;
    let work = tempfile::Builder::new()
        .prefix("ingest-")
        .tempdir_in(scratch)?;
    fs::write(
        work.path().join("class.json"),
        serde_json::to_vec_pretty(&info)?,
    )?;
    let mut sizes = BTreeMap::new();
    for book in &books {
        let key = book.storage_key.clone();
        let dir = work.path().join("books").join(book.id.to_string());
        let storage = app.storage.clone();
        let pages = book.pages;
        let structure = spawn_blocking(move || stage(&storage, &key, &dir, pages)).await??;
        query("UPDATE books SET structure_json=? WHERE id=? AND storage_key=?")
            .bind(Json(structure))
            .bind(book.id)
            .bind(&book.storage_key)
            .execute(&app.db)
            .await?;
        sizes.insert(book.id, pages);
    }
    app.events
        .emit("progress", id, None, "curriculum", 50, "active");
    let output = planner::generate(claude, root, work.path(), id, &sizes).await?;

    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    // A new upload requests a new plan for the whole class. Discard the
    // partial result and let the next pass pick up the new books as well.
    if sources(&mut tx, id).await? != books {
        return Ok(());
    }
    let current: Class = query_as("SELECT * FROM classes WHERE id=?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    ensure!(
        class == current && previous == version(&mut tx, id).await?,
        "Class or plan changed during planning"
    );
    plans::insert_planned(&mut tx, output).await?;
    finish(&mut tx, id, "done").await?;
    tx.commit().await?;
    app.events
        .emit("plan_ready", id, None, "curriculum", 100, "draft");
    Ok(())
}

fn stage(storage: &LocalStorage, key: &str, dir: &Path, count: u32) -> Result<BookStructure> {
    fs::create_dir_all(dir.join("pages"))?;
    let pdf = dir.join("source.pdf");
    io::copy(&mut storage.open_file(key)?, &mut fs::File::create(&pdf)?)?;
    let book = extract(&pdf).context("Could not extract PDF text and headings")?;
    fs::remove_file(pdf)?;
    ensure!(book.pages.len() == count as usize, "Page count changed");
    let prefix = key.strip_suffix(".pdf").context("Invalid PDF key")?;
    let save = |name: &str, data: &[u8]| -> Result<()> {
        storage.put(&format!("{prefix}/{name}"), PutSource::Bytes(data))?;
        fs::write(dir.join(name), data)?;
        Ok(())
    };
    for (i, page) in book.pages.iter().enumerate() {
        save(&format!("pages/{:04}.txt", i + 1), page.as_bytes())?;
    }
    save(
        "book-structure.json",
        &serde_json::to_vec_pretty(&book.structure)?,
    )?;
    Ok(book.structure)
}
