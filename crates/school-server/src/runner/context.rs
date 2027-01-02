use super::Work;
use crate::{classes, reviews};
use anyhow::{Context, Result, ensure};
use school_core::{
    domain::{BookRef, ItemKind},
    storage::Storage,
};
use serde_json::{Value, json};
use sqlx::{query_as, types::Json};
use std::collections::BTreeSet;

#[derive(sqlx::FromRow)]
struct Related {
    id: u32,
    part_id: u32,
    status: String,
    title: String,
    goal: String,
    kind: ItemKind,
    prefix: Option<String>,
    book_refs_json: Json<Vec<BookRef>>,
}

impl Work<'_> {
    pub(super) async fn context(&self) -> Result<()> {
        let mut db = self.app.db.acquire().await?;
        let class = classes::load(&mut db, self.class).await?;
        let (grade_ar,grade_en,branch):(String,String,String)=query_as(
            "SELECT g.name_ar,g.name_en,b.kind FROM grades g JOIN branches b ON b.grade_id=g.id WHERE b.id=?"
        ).bind(class.branch_id).fetch_one(&mut *db).await?;
        let grade = if class.language == "ar" {
            grade_ar
        } else {
            grade_en
        };
        let item = reviews::load(&mut db, self.item).await?;
        let (chapter, part): (String, String) = query_as(
            "SELECT c.title,p.title FROM items i JOIN parts p ON p.id=i.part_id
             JOIN chapters c ON c.id=p.chapter_id WHERE i.id=?",
        )
        .bind(self.item)
        .fetch_one(&mut *db)
        .await?;
        // Curriculum order, even when manual retries ran out of sequence.
        let previous: Vec<(String, String)> = query_as(
            "SELECT i.title,i.goal FROM class_items i JOIN class_items me ON i.plan_id=me.plan_id
             WHERE me.id=? AND (i.chapter_ord,i.part_ord,i.ord)<(me.chapter_ord,me.part_ord,me.ord)
             ORDER BY i.chapter_ord DESC,i.part_ord DESC,i.ord DESC LIMIT 3",
        )
        .bind(self.item)
        .fetch_all(&mut *db)
        .await?;
        let previous: Vec<_> = previous
            .into_iter()
            .rev()
            .map(|(title, goal)| json!({"title":title,"goal":goal}))
            .collect();
        // The end card names the next lesson (B4), so practice and review items are skipped.
        let next: Option<(String, String)> = query_as(
            "SELECT i.title,i.goal FROM class_items i JOIN class_items me ON i.plan_id=me.plan_id
             WHERE me.id=? AND i.kind='video'
             AND (i.chapter_ord,i.part_ord,i.ord)>(me.chapter_ord,me.part_ord,me.ord)
             ORDER BY i.chapter_ord,i.part_ord,i.ord LIMIT 1",
        )
        .bind(self.item)
        .fetch_optional(&mut *db)
        .await?;
        let next = next.map(|(title, goal)| json!({"title":title,"goal":goal}));
        let mut refs = item.book_refs.clone();
        let mut approved = vec![];
        if self.kind != ItemKind::Video {
            let related: Vec<Related> = query_as(
                "SELECT i.*,r.prefix FROM class_items me JOIN class_items i
               ON i.plan_id=me.plan_id AND i.chapter_ord=me.chapter_ord
               LEFT JOIN item_versions v ON v.id=i.current_version_id
               LEFT JOIN pipeline_runs r ON r.item_id=i.id AND r.version=v.version
               WHERE me.id=? AND i.id<>me.id AND (i.part_id=me.part_id OR ?)
               ORDER BY i.part_ord,i.ord",
            )
            .bind(self.item)
            .bind(self.kind == ItemKind::ChapterReview)
            .fetch_all(&mut *db)
            .await?;
            for row in related {
                if self.kind == ItemKind::ChapterReview {
                    refs.extend(row.book_refs_json.0);
                }
                if row.status != "done" {
                    continue;
                }
                let Some(prefix) = row.prefix else { continue };
                let mut material =
                    json!({"itemId":row.id,"partId":row.part_id,"title":row.title,"goal":row.goal});
                let page = super::page_name(row.kind);
                for (field, file) in [
                    ("page", format!("{page}.page.json")),
                    ("script", "script.json".to_owned()),
                ] {
                    if field == "script" && row.kind != ItemKind::Video {
                        continue;
                    }
                    let value: Value = serde_json::from_slice(
                        &self.app.storage.get(&format!("{prefix}/{file}"))?,
                    )?;
                    if value["stub"] != true {
                        material[field] = value;
                    }
                }
                approved.push(material);
            }
        }
        let books: Vec<(u32, String, String, u32)> =
            query_as("SELECT id,title,storage_key,pages FROM books WHERE class_id=?")
                .bind(self.class)
                .fetch_all(&mut *db)
                .await?;
        drop(db);
        let mut selected = BTreeSet::new();
        let mut pages = vec![];
        for r in refs {
            let (id, title, key, size) = books
                .iter()
                .find(|b| b.0 == r.book_id)
                .context("Unknown reference book")?;
            ensure!(
                r.page_start > 0 && r.page_start <= r.page_end && r.page_end <= *size,
                "Invalid page range"
            );
            let prefix = key.strip_suffix(".pdf").context("Invalid book key")?;
            for n in r.page_start..=r.page_end {
                if !selected.insert((*id, n)) {
                    continue;
                }
                let text = String::from_utf8(
                    self.app
                        .storage
                        .get(&format!("{prefix}/pages/{n:04}.txt"))?,
                )?;
                let image = format!("books/{id}/images/{n:04}.png");
                ensure!(
                    self.app.storage.open_file(&image)?.metadata()?.len() > 0,
                    "Missing page image {n}"
                );
                pages.push(json!({"bookId":id,"bookTitle":title,"page":n,"headingPath":r.heading_path,"text":text,"imagePath":image}));
            }
        }
        ensure!(!pages.is_empty(), "No book pages");
        let context = json!({"class":class,"grade":grade,"branch":branch,"itemId":item.id,"kind":item.kind,"title":item.title,"goal":item.goal,
            "chapter":chapter,"part":part,"bookRefs":item.book_refs,"language":class.language,
            "previousItems":previous,"nextLesson":next,"approved":approved,"pages":pages});
        self.save("context.json", &serde_json::to_vec_pretty(&context)?)
    }
}
