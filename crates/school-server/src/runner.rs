//! The pipeline is intentionally opt-in until real executors are available.
//! Each version has its own durable work prefix, including intermediate files.
mod aivideo;
mod context;
mod media;
mod pages;
mod stage;
mod video;
use std::{path::PathBuf, sync::Arc, time::Duration};

use anyhow::{Context, Result, ensure};
use school_core::{
    domain::{Item, ItemKind, QaSummary, VersionReason},
    storage::{PutSource, Storage},
};
use serde::Deserialize;
use sqlx::{query, query_as, query_scalar, types::Json};

use crate::{Studio, json, reviews};

pub(super) struct Pipeline {
    video: bool,
    root: PathBuf,
    delay: Duration,
    pages: Option<pages::Engine>,
}

impl Studio {
    pub fn with_stub_pipeline(mut self, root: PathBuf, delay: Duration) -> Self {
        self.pipeline = Some(Arc::new(Pipeline {
            video: false,
            root,
            delay,
            pages: None,
        }));
        self
    }

    pub fn with_video_pipeline(self, project: PathBuf, claude: PathBuf) -> Self {
        let mut studio = self.with_page_pipeline(project, claude);
        Arc::get_mut(studio.pipeline.as_mut().unwrap())
            .unwrap()
            .video = true;
        studio
    }
    pub fn with_page_pipeline(mut self, project: PathBuf, claude: PathBuf) -> Self {
        self.pipeline = Some(Arc::new(Pipeline {
            video: false,
            root: project.join("pipeline"),
            delay: Duration::ZERO,
            pages: Some(pages::Engine { project, claude }),
        }));
        self
    }
}

fn page_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Video => "lesson",
        ItemKind::Practice => "practice",
        ItemKind::ChapterReview => "review",
    }
}

fn stages(kind: ItemKind) -> Vec<&'static str> {
    let mut names = vec!["context"];
    match kind {
        ItemKind::Video => names.extend([
            "script",
            "criteria-check",
            "route",
            "scene-specs",
            "voice",
            "build-scenes",
            "render",
            "assemble",
            "qa",
            "lesson-page-writer",
        ]),
        ItemKind::Practice => names.push("practice-writer"),
        ItemKind::ChapterReview => names.push("review-writer"),
    }
    names.extend(["page-check", "render-page", "publish"]);
    names
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    rerun_from: String,
    stages: Vec<String>,
}

struct Work<'a> {
    app: &'a Studio,
    pipeline: &'a Pipeline,
    class: u32,
    item: u32,
    version: u32,
    kind: ItemKind,
    prefix: String,
}

/// One check, then up to three rounds of correcting and checking again.
const MAX_CHECKS: u32 = 4;

impl Work<'_> {
    async fn checks(&self, stage: &str) -> Result<u32> {
        Ok(
            query_scalar("SELECT COUNT(*) FROM jobs WHERE run_key=? AND stage=?")
                .bind(&self.prefix)
                .bind(stage)
                .fetch_one(&self.app.db)
                .await?,
        )
    }
    fn key(&self, name: &str) -> String {
        format!("{}/{name}", self.prefix)
    }
    fn save(&self, name: &str, bytes: &[u8]) -> Result<()> {
        self.app
            .storage
            .put(&self.key(name), PutSource::Bytes(bytes))?;
        Ok(())
    }
}

// The stub uses the note pins only. Phase 6 replaces this policy with
// feedback-triage, keeping the revision-plan.json contract.
pub(super) async fn triage(app: &Studio, class: u32, id: u32) -> Result<()> {
    let mut db = app.db.acquire().await?;
    let row: Option<(u32,u32,ItemKind,Option<String>)> = query_as(
        "SELECT r.id,v.version,i.kind,p.prefix FROM items i JOIN item_versions v ON v.id=i.current_version_id
         JOIN reviews r ON r.item_version_id=v.id LEFT JOIN pipeline_runs p ON p.item_id=i.id AND p.version=v.version
         WHERE i.id=? AND i.status='changes_requested' AND i.revision_plan_key IS NULL
         AND r.decision='request_changes' ORDER BY r.id DESC LIMIT 1",
    ).bind(id).fetch_optional(&mut *db).await?;
    let Some((review, version, kind, previous)) = row else {
        return Ok(());
    };
    let notes: Vec<school_core::domain::ReviewNote> =
        query_as("SELECT * FROM review_notes WHERE review_id=? ORDER BY id")
            .bind(review)
            .fetch_all(&mut *db)
            .await?;
    drop(db);
    let names = stages(kind);
    let first = if previous.is_none() {
        "context"
    } else if kind != ItemKind::Video || notes.iter().all(|n| n.note.section.is_some()) {
        match kind {
            ItemKind::Video => "lesson-page-writer",
            ItemKind::Practice => "practice-writer",
            ItemKind::ChapterReview => "review-writer",
        }
    } else if notes.iter().all(|n| n.note.at_sec.is_some()) {
        "voice"
    } else {
        "script"
    };
    let mut touched: Vec<_> = names
        .iter()
        .skip_while(|&&name| name != first)
        .copied()
        .collect();
    if first == "voice" {
        touched.retain(|s| matches!(*s, "voice" | "assemble" | "qa" | "publish"));
    }
    let plan = json!({"rerunFrom":first,"stages":touched});
    let prefix = previous.unwrap_or_else(|| format!("outputs/legacy/{class}/{id}/v{version}"));
    let work = Work {
        app,
        pipeline: app.pipeline.as_deref().context("Pipeline disabled")?,
        class,
        item: id,
        kind,
        version,
        prefix: format!("{prefix}/feedback-{review}"),
    };
    work.save("notes.json", &serde_json::to_vec(&json!({"notes":notes}))?)?;
    work.stage("feedback-triage", None, Some(&plan)).await?;
    let mut tx = app.write().await?;
    if let Some(proposals) = work.read_json("revision-plan.json")?["proposals"].as_array() {
        for proposal in proposals {
            query("UPDATE criteria_proposals SET proposed_text=? WHERE review_note_id=? AND status='pending' AND review_note_id IN (SELECT id FROM review_notes WHERE review_id=? AND apply_to_all=1)")
            .bind(proposal["ruleText"].as_str()).bind(proposal["noteId"].as_i64()).bind(review).execute(&mut *tx).await?;
        }
    }
    query("UPDATE items SET revision_plan_key=? WHERE id=? AND status='changes_requested' AND revision_plan_key IS NULL")
        .bind(work.key("revision-plan.json")).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn execute(app: &Studio, class: u32, id: u32, version: u32) -> Result<Item> {
    let (prefix, reason, criteria, kind, plan_key): (
        String,
        VersionReason,
        u32,
        ItemKind,
        Option<String>,
    ) = query_as(
        "SELECT r.prefix,r.reason,r.criteria,i.kind,i.revision_plan_key FROM pipeline_runs r
         JOIN items i ON i.id=r.item_id WHERE item_id=? AND version=?",
    )
    .bind(id)
    .bind(version)
    .fetch_one(&app.db)
    .await?;
    let work = Work {
        app,
        pipeline: app.pipeline.as_deref().context("Pipeline disabled")?,
        class,
        item: id,
        version,
        kind,
        prefix,
    };
    let names = stages(kind);
    let mut reuse = None;
    if let Some(key) = plan_key {
        let mut plan: Revision = serde_json::from_slice(&app.storage.get(&key)?)?;
        let start = names
            .iter()
            .position(|s| *s == plan.rerun_from)
            .context("Unknown rerunFrom")?;
        if plan.stages.is_empty() {
            plan.stages = names[start..].iter().map(|s| s.to_string()).collect();
        }
        ensure!(
            plan.stages.contains(&plan.rerun_from)
                && plan
                    .stages
                    .iter()
                    .all(|s| names[start..].contains(&s.as_str())),
            "Invalid revision stages"
        );
        let previous: Option<String> =
            query_scalar("SELECT prefix FROM pipeline_runs WHERE item_id=? AND version=?")
                .bind(id)
                .bind(version - 1)
                .fetch_optional(&app.db)
                .await?;
        if let Some(previous) = previous {
            // A placeholder context has no book pages. Rebuild on a mode change
            // instead of copying incompatible inputs into a real revision.
            let old: serde_json::Value =
                serde_json::from_slice(&app.storage.get(&format!("{previous}/context.json"))?)?;
            if (old["stub"] != true) == work.pipeline.pages.is_some() {
                reuse = Some((previous, plan.stages));
            }
        }
    }
    let mut warnings = vec![];
    let mut outputs = vec![];
    let mut script_checked = false;
    let mut real_video = false;
    let mut real_page = false;
    let mut checked = false;
    for name in names {
        let copy = reuse
            .as_ref()
            .filter(|(_, touched)| name != "publish" && !touched.iter().any(|s| s == name))
            .map(|(old, _)| old.as_str());
        let mut result = work
            .stage(name, copy, None)
            .await
            .with_context(|| format!("Stage {name}"))?;
        // M10: the screen must use the voice's words. Anything left after the rewrites goes to the QA stage.
        if name == "route" && copy.is_none() && result.real {
            for _ in 0..2 {
                let misses = work.screen_mismatch()?;
                if misses.is_empty() {
                    break;
                }
                let report = serde_json::json!({"pass":false,"needsCorrection":true,"rules":[{"id":"M10","pass":false,"note":format!("Use only words the voice says in the same scene, taken from its tts. {}", misses.join(". "))}]});
                result = work.stage(name, None, Some(&report)).await?;
            }
        }
        // A failed check is corrected and checked again, so only what the agents cannot settle reaches review.
        // Checks are counted in the database, so a resumed run does not start the rounds over.
        if copy.is_none() && result.real {
            let fixes: &[&str] = match name {
                "criteria-check" => &["script"],
                "qa" => &["route", "scene-specs", "build-scenes", "render", "assemble"],
                "page-check" => &[pages::writer(kind)],
                _ => &[],
            };
            while !fixes.is_empty()
                && !result.warnings.is_empty()
                && work.checks(name).await? < MAX_CHECKS
            {
                let report = work.read_json(&format!("{name}.json"))?;
                if report["needsCorrection"] == false {
                    break;
                }
                // A rewrite that fails leaves the last good version and its warnings for review.
                let (rewrite, rest) = fixes.split_first().context("No correction stage")?;
                if let Err(e) = work.stage(rewrite, None, Some(&report)).await {
                    eprintln!("Correction of item {id} stopped at {rewrite}: {e:#}");
                    break;
                }
                for stage in rest {
                    work.stage(stage, None, Some(&report)).await?;
                }
                result = work.stage(name, None, Some(&report)).await?;
            }
        }
        if name == "qa" && copy.is_none() && result.real {
            let misses = work.screen_mismatch()?;
            if !misses.is_empty() {
                result.warnings.push(format!("M10: {}", misses.join(". ")));
            }
        }
        warnings.extend(result.warnings);
        if name == "criteria-check" {
            script_checked = result.real;
        }
        if name == "assemble" {
            real_video = result.real;
        }
        if name == "render-page" {
            real_page = result.real;
        }
        if name == "page-check" {
            checked = result.real;
        }
        if name == "publish" {
            outputs.splice(..0, result.files.iter().map(|file| work.key(file)));
            continue;
        }
        for file in result.files {
            if file == "captions.vtt" && result.real && !work.subtitles()? {
                continue;
            }
            if matches!(
                file.as_str(),
                "script.json"
                    | "criteria-check.json"
                    | "video.mp4"
                    | "thumb.jpg"
                    | "captions.vtt"
                    | "lesson.html"
                    | "practice.html"
                    | "review.html"
            ) {
                outputs.push(work.key(&file));
            }
        }
    }
    // The script and the page check read the same book pages, so they can report the same thing.
    let mut seen = std::collections::HashSet::new();
    warnings.retain(|w: &String| seen.insert(w.clone()));
    let passed = (!real_video || script_checked)
        && warnings.iter().all(|warning| warning.starts_with("Book: "));
    if !real_page && !real_video {
        warnings.push("Stub outputs only. No real lesson or media was generated.".into());
    } else if real_video && !real_page {
        warnings.push("Lesson page unavailable. Video is ready.".into());
    } else if kind == ItemKind::Video && !real_video {
        warnings
            .push("Stub outputs for video only. The lesson page is available for review.".into());
    }
    if real_video && !script_checked {
        warnings.push("Script criteria check unavailable. Review the script manually.".into());
    }
    if real_page && !checked {
        warnings.push("Page check unavailable. Review the page manually.".into());
    }
    let qa = QaSummary {
        warnings,
        passed: Some(passed),
    };
    let mut tx = app.write().await?;
    let version_id: u32 = query_scalar(
        "INSERT INTO item_versions(item_id,version,reason,criteria_version,outputs_json,qa_json)
        VALUES(?,?,?,?,?,?) RETURNING id",
    )
    .bind(id)
    .bind(version)
    .bind(reason)
    .bind(criteria)
    .bind(Json(outputs))
    .bind(Json(qa))
    .fetch_one(&mut *tx)
    .await?;
    let changed=query(
        "UPDATE items SET status='in_review',current_version_id=?,criteria_version=?,revision_plan_key=NULL,
         finished_at=CURRENT_TIMESTAMP WHERE id=? AND status='active'",
    ).bind(version_id).bind(criteria).bind(id).execute(&mut *tx).await?;
    ensure!(
        changed.rows_affected() == 1,
        "The active item changed before publication"
    );
    let item = reviews::load(&mut tx, id).await?;
    tx.commit().await?;
    app.events
        .emit("review_ready", class, Some(id), "publish", 100, "in_review");
    Ok(item)
}
