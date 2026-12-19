//! Local calendar slots, including the most recent missed slot on startup.
//! Claim and date stamp commit together. No SQL lock is held during rendering.

use axum::http::StatusCode;
use chrono::{Local, NaiveDateTime};
use school_core::{
    domain::{ClassStatus, Item, ItemStatus, VersionReason},
    storage::OutputKey,
};
use sqlx::{query, query_as, query_scalar};
use tokio_cron_scheduler::{Job, JobScheduler};
use uuid::Uuid;

use crate::{ApiError, Result, Studio, classes, conflict, criteria, reviews, runner, settings};

#[derive(Clone, Copy)]
pub(super) enum Request {
    Next(u32),
    Revision(u32),
    Night(u32, NaiveDateTime),
}

impl Studio {
    pub async fn start_scheduler(&self) -> anyhow::Result<Option<JobScheduler>> {
        if self.pipeline.is_none() {
            return Ok(None);
        }
        settings::nightly(&mut *self.db.acquire().await?).await?;
        // Startup is the recovery boundary. Do not leave stale progress in /activity.
        query(
            "UPDATE jobs SET status='failed',finished_at=CURRENT_TIMESTAMP
               WHERE run_key IS NOT NULL AND status='active'",
        )
        .execute(&self.db)
        .await?;
        let scheduler = JobScheduler::new().await?;
        let app = self.clone();
        // Check the local minute so live settings, DST and sleep/wake do not
        // require rebuilding the cron job or assuming a 24-hour interval.
        scheduler
            .add(Job::new_async("0 * * * * *", move |_, _| {
                let app = app.clone();
                Box::pin(async move { app.tick().await })
            })?)
            .await?;
        scheduler.start().await?;
        let app = self.clone();
        tokio::spawn(async move { app.tick().await });
        Ok(Some(scheduler))
    }

    async fn tick(&self) {
        if let Err(e) = self.run_due(Local::now().naive_local()).await {
            eprintln!("Nightly scheduler failed: {e:#}");
        }
    }

    /// The clock is explicit so tests can advance nights without changing the Mac clock.
    pub async fn run_due(&self, now: NaiveDateTime) -> anyhow::Result<()> {
        if self.pipeline.is_none() {
            return Ok(());
        }
        let Ok(_guard) = self.serial.try_lock() else {
            return Ok(());
        };
        let at = settings::nightly(&mut *self.db.acquire().await?).await?;
        let mut date = now.date();
        if now.time() < at {
            date = date
                .pred_opt()
                .ok_or_else(|| anyhow::anyhow!("Invalid local date"))?;
        }
        let slot = date.and_time(at);
        let pending: Vec<(u32, u32)> = query_as(
            "SELECT class_id,id FROM class_items WHERE status='changes_requested'
             AND revision_plan_key IS NULL ORDER BY id",
        )
        .fetch_all(&self.db)
        .await?;
        for (class, id) in pending {
            if let Err(e) = runner::triage(self, class, id).await {
                eprintln!("Feedback triage for item {id} failed: {e:#}");
            }
        }
        let classes: Vec<u32> = query_scalar(
            "SELECT c.id FROM classes c WHERE c.status='running' AND (
                EXISTS(SELECT 1 FROM active_items_by_class a WHERE a.class_id=c.id)
                OR (coalesce(c.last_run_date,'')<? AND datetime(c.started_at,'localtime')<=?))
             ORDER BY c.started_at,c.id",
        )
        .bind(date.to_string())
        .bind(slot.to_string())
        .fetch_all(&self.db)
        .await?;
        for id in classes {
            if let Err(e) = self.dispatch(Request::Night(id, slot)).await {
                eprintln!("Class {id} nightly run failed: {e}");
            }
        }
        Ok(())
    }

    pub(super) async fn manual(self, request: Request) -> Result<Item> {
        if self.pipeline.is_none() {
            return Err(conflict(
                "Item generation is disabled. Set PIPELINE_MODE=pages or stub",
            ));
        }
        // A closing HTTP client must not cancel an already claimed run.
        tokio::spawn(async move {
            let _guard = self.serial.lock().await;
            self.dispatch(request)
                .await?
                .ok_or_else(|| conflict("No eligible item"))
        })
        .await
        .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "Runner stopped"))?
    }

    async fn dispatch(&self, request: Request) -> Result<Option<Item>> {
        let mut tx = self.write().await?;
        let class = match request {
            Request::Night(class, _) | Request::Next(class) => class,
            Request::Revision(id) => reviews::owner(&mut tx, id).await?,
        };
        let row = classes::load(&mut tx, class).await?;
        if row.status != ClassStatus::Running
            && !(row.status == ClassStatus::Paused && matches!(request, Request::Revision(_)))
        {
            return Err(conflict("Class must be running"));
        }
        let active: Option<u32> =
            query_scalar("SELECT item_id FROM active_items_by_class WHERE class_id=?")
                .bind(class)
                .fetch_optional(&mut *tx)
                .await?;
        if let Request::Night(_, slot) = request {
            let claimed = query(
                "UPDATE classes SET last_run_date=? WHERE id=? AND coalesce(last_run_date,'')<?
                    AND datetime(started_at,'localtime')<=?",
            )
            .bind(slot.date().to_string())
            .bind(class)
            .bind(slot.date().to_string())
            .bind(slot.to_string())
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if claimed == 0 && active.is_none() {
                return Ok(None);
            }
        } else if active.is_some() {
            return Err(conflict("Another item is active"));
        }
        let revision: Option<u32> = query_scalar(
            "SELECT i.id FROM class_items i JOIN plans p ON p.id=i.plan_id
            WHERE i.class_id=? AND p.status='approved' AND i.revision_plan_key IS NOT NULL
            AND i.status IN ('changes_requested','failed','queued')
            ORDER BY i.finished_at,i.id LIMIT 1",
        )
        .bind(class)
        .fetch_optional(&mut *tx)
        .await?;
        let id = if let Some(id) = active {
            id
        } else if let Request::Revision(id) = request {
            let ready: bool = query_scalar(
                "SELECT status='changes_requested' AND revision_plan_key IS NOT NULL FROM items WHERE id=?",
            ).bind(id).fetch_one(&mut *tx).await?;
            if !ready {
                return Err(conflict("No revision plan is ready"));
            }
            id
        } else if let Some(id) = revision {
            id
        } else {
            let blocked: bool = query_scalar(
                "SELECT count(*) >= (SELECT CAST(value AS INTEGER) FROM settings WHERE key='review_backlog_limit')
                 FROM class_items WHERE class_id=? AND status='in_review'",
            ).bind(class).fetch_one(&mut *tx).await?;
            if blocked {
                tx.commit().await?;
                self.events.emit(
                    "night_skipped",
                    class,
                    None,
                    "schedule",
                    0,
                    "review_backlog",
                );
                if matches!(request, Request::Night(..)) {
                    return Ok(None);
                }
                return Err(conflict("Review backlog limit reached"));
            }
            let queued: Option<u32> = query_scalar(
                "SELECT i.id FROM class_items i JOIN plans p ON p.id=i.plan_id
                WHERE i.class_id=? AND p.status='approved' AND i.status IN ('queued','failed')
                ORDER BY i.status='failed' DESC,i.retry_priority DESC,i.chapter_ord,i.part_ord,i.ord,i.id LIMIT 1",
            )
                .bind(class).fetch_optional(&mut *tx).await?;
            let Some(id) = queued else {
                tx.commit().await?;
                return Ok(None);
            };
            id
        };
        let version: u32 =
            query_scalar("SELECT coalesce(max(version),0)+1 FROM item_versions WHERE item_id=?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        if active.is_none() {
            self.begin_version(&mut tx, class, id, version).await?;
        }
        tx.commit().await?;
        match runner::execute(self, class, id, version).await {
            Ok(item) => Ok(Some(item)),
            Err(e) => {
                let mut tx = self.write().await?;
                query("UPDATE jobs SET status='failed',finished_at=CURRENT_TIMESTAMP WHERE item_id=? AND status='active'")
                    .bind(id).execute(&mut *tx).await?;
                query("UPDATE items SET status='failed',finished_at=CURRENT_TIMESTAMP,error=? WHERE id=? AND status='active'")
                    .bind(format!("{e:#}")).bind(id).execute(&mut *tx).await?;
                tx.commit().await?;
                self.events
                    .emit("item_failed", class, Some(id), "pipeline", 0, "failed");
                eprintln!("Pipeline failed for item {id}: {e:#}");
                Err(ApiError(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Item failed. See its job log",
                ))
            }
        }
    }

    async fn begin_version(
        &self,
        tx: &mut sqlx::SqliteConnection,
        class: u32,
        id: u32,
        version: u32,
    ) -> Result<()> {
        let item = reviews::load(tx, id).await?;
        let reason = if item.current_version_id.is_some() {
            VersionReason::Revision
        } else if item.status == ItemStatus::Failed
            || item.attempts > 0
            || query_scalar::<_, bool>("SELECT retry_priority>0 FROM items WHERE id=?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?
        {
            VersionReason::Retry
        } else {
            VersionReason::First
        };
        let criteria =
            criteria::version(&tokio::fs::read_to_string(self.criteria.as_ref()).await?)?;
        let (grade, branch, chapter, part): (_, _, u32, u32) = query_as(
                "SELECT b.grade_id,b.kind,
                    (SELECT count(*) FROM chapters ch WHERE ch.plan_id=i.plan_id AND ch.ord<=i.chapter_ord),
                    (SELECT count(*) FROM parts pt WHERE pt.chapter_id=p.chapter_id AND pt.ord<=i.part_ord)
                 FROM class_items i JOIN parts p ON p.id=i.part_id
                 JOIN classes c ON c.id=i.class_id JOIN branches b ON b.id=c.branch_id WHERE i.id=?",
            )
                .bind(id).fetch_one(&mut *tx).await?;
        let prefix = OutputKey {
            grade,
            branch,
            class: &class.to_string(),
            chapter,
            part,
            item: id,
        }
        .file(&format!("v{version}-{}", Uuid::new_v4()))?;
        query(
            "INSERT INTO pipeline_runs(item_id,version,prefix,reason,criteria) VALUES(?,?,?,?,?)
                  ON CONFLICT(item_id,version) DO UPDATE SET reason=excluded.reason",
        )
        .bind(id)
        .bind(version)
        .bind(prefix)
        .bind(reason)
        .bind(criteria)
        .execute(&mut *tx)
        .await?;
        query(
            "UPDATE items SET status='active',started_at=CURRENT_TIMESTAMP,finished_at=NULL,
                error=NULL,attempts=attempts+1,retry_priority=0 WHERE id=?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;

        Ok(())
    }
}
