//! One local consumer of the durable upload queue. No transaction is held
//! while Poppler or the curriculum planner is running.
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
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
        let book_id = book.id;
        let structure =
            spawn_blocking(move || stage(&storage, &key, &dir, book_id, pages)).await??;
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

fn stage(
    storage: &LocalStorage,
    key: &str,
    dir: &Path,
    book_id: u32,
    count: u32,
) -> Result<BookStructure> {
    fs::create_dir_all(dir.join("pages"))?;
    let pdf = dir.join("source.pdf");
    io::copy(&mut storage.open_file(key)?, &mut fs::File::create(&pdf)?)?;
    let book = extract(&pdf).context("Could not extract PDF text and headings")?;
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
    render_pages(storage, &pdf, dir, book_id, count)?;
    let toc_key = format!("books/{book_id}/toc.txt");
    let mut toc = String::new();
    for page in book.contents_pages {
        toc.push_str(&format!(
            "PDF page {page} (images/{page:04}.png)\n{}\n\n",
            book.pages[page as usize - 1].trim()
        ));
    }
    if !toc.is_empty() {
        fs::write(dir.join("toc.txt"), &toc)?;
        storage.put(&toc_key, PutSource::Bytes(toc.as_bytes()))?;
    } else if let Err(e) = storage.delete(&toc_key)
        && e.kind() != io::ErrorKind::NotFound
    {
        return Err(e.into());
    }
    Ok(book.structure)
}

fn render_pages(
    storage: &LocalStorage,
    pdf: &Path,
    dir: &Path,
    book_id: u32,
    count: u32,
) -> Result<()> {
    let images = dir.join("images");
    fs::create_dir_all(&images)?;
    let output = Command::new("pdftoppm")
        .args(["-r", "150", "-png"])
        .arg(pdf)
        .arg(images.join("page"))
        .output()
        .context("Could not launch pdftoppm")?;
    ensure!(
        output.status.success(),
        "Page rendering failed ({})",
        output.status
    );
    fs::remove_file(pdf)?;
    // Poppler pads suffixes to the width of the last page. Use the same
    // four-digit names as the text files, including for short books.
    let width = count.to_string().len();
    let prefix = format!("books/{book_id}");
    for n in 1..=count {
        let path = images.join(format!("{n:04}.png"));
        fs::rename(images.join(format!("page-{n:0width$}.png")), &path)
            .with_context(|| format!("Missing rendered page {n}"))?;
        storage.put(
            &format!("{prefix}/images/{n:04}.png"),
            PutSource::Path(&path),
        )?;
    }
    // Book row IDs can be reused after a class deletion. Only prune
    // numbered render outputs beyond this book's last page.
    let folder = format!("{prefix}/images/");
    for key in storage.list(&folder)? {
        if let Some(n) = key
            .strip_prefix(&folder)
            .and_then(|s| s.strip_suffix(".png"))
            .and_then(|s| s.parse::<u32>().ok())
            && n > count
            && key == format!("{folder}{n:04}.png")
        {
            storage.delete(&key)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the local Intermediate 1 maths PDF under data/books"]
    fn real_maths_book() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let source = root.join("books/كتاب الرياضيات اول متوسط.pdf");
        fs::create_dir_all(root.join("work"))?;
        let scratch = tempfile::Builder::new()
            .prefix("real-book-")
            .tempdir_in(root.join("work"))?;
        let storage = LocalStorage::new(scratch.path())?;
        let key = "books/1/source.pdf";
        storage.put(key, PutSource::Path(&source))?;
        let dir = scratch.path().join("planner/books/1");
        let book = stage(&storage, key, &dir, 1, 196)?;
        let chapters = &book.0;
        assert_eq!(chapters.len(), 7);
        assert_eq!(chapters.iter().map(|c| c.children.len()).sum::<usize>(), 40);
        assert_eq!(chapters[0].page_start, 7);
        assert_eq!(chapters.last().unwrap().page_end, 196);
        // Printed pre-test, lesson and chapter test starts on PDF pages 4–5.
        // The final exercises remain within the last chapter, outside its lessons.
        let starts: &[&[u32]] = &[
            &[7, 8, 12, 16, 20, 24, 28, 30],
            &[32, 33, 37, 41, 45, 49, 53, 57],
            &[59, 60, 64, 68, 72, 76, 80],
            &[82, 83, 87, 91, 95, 99, 103],
            &[105, 106, 110, 114, 118, 122, 126, 128],
            &[130, 131, 135, 139, 143, 147, 151, 155],
            &[157, 158, 162, 166, 170, 174, 178, 182],
        ];
        for (i, chapter) in chapters.iter().enumerate() {
            let pages = starts[i];
            assert_eq!(chapter.page_start, pages[0]);
            assert_eq!(
                chapter.page_end,
                starts.get(i + 1).map_or(196, |next| next[0] - 1)
            );
            assert_eq!(chapter.children.len(), pages.len() - 2);
            for (lesson, pair) in chapter.children.iter().zip(pages[1..].windows(2)) {
                assert_eq!((lesson.page_start, lesson.page_end), (pair[0], pair[1] - 1));
            }
            for h in std::iter::once(chapter).chain(&chapter.children) {
                assert!(
                    chapter.page_start <= h.page_start
                        && h.page_start <= h.page_end
                        && h.page_end <= chapter.page_end
                );
                for bad in ["�", "األ", "اإل", "اآل", "[]", "[ ]", "]["] {
                    assert!(!h.title.contains(bad), "{}", h.title);
                }
            }
        }
        let toc = fs::read_to_string(dir.join("toc.txt"))?;
        assert_eq!(toc.as_bytes(), storage.get("books/1/toc.txt")?);
        assert!(toc.contains("images/0004.png") && toc.contains("images/0005.png"));
        assert_eq!(storage.list("books/1/images/")?.len(), 196);
        for n in 1..=196 {
            let key = format!("images/{n:04}.png");
            let image = storage.get(&format!("books/1/{key}"))?;
            assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert!(image.ends_with(b"IEND\xaeB\x60\x82"));
            assert_eq!(image, fs::read(dir.join(key))?);
        }
        Ok(())
    }
}
