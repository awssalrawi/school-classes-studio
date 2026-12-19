use axum::extract::State;
use chrono::NaiveTime;
use serde::Deserialize;
use sqlx::{SqliteConnection, query, query_scalar};
use std::env;

use crate::{Json, Result, Studio, Value, bad, json};

fn parse_time(value: &str) -> Result<NaiveTime> {
    if value.len() != 5 {
        return Err(bad("Expected nightlyAt in HH:MM format"));
    }
    NaiveTime::parse_from_str(value, "%H:%M").map_err(|_| bad("Invalid nightlyAt"))
}

pub async fn nightly(db: &mut SqliteConnection) -> Result<NaiveTime> {
    let value: Option<String> = query_scalar("SELECT value FROM settings WHERE key='nightly_at'")
        .fetch_optional(db)
        .await?;
    parse_time(
        &value
            .or_else(|| env::var("NIGHTLY_AT").ok())
            .unwrap_or_else(|| "23:00".into()),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Changes {
    ai_video_enabled: Option<bool>,
    nightly_at: Option<String>,
    review_backlog_limit: Option<u32>,
}

pub(crate) async fn ai_enabled(db: &sqlx::SqlitePool) -> sqlx::Result<bool> {
    Ok(
        query_scalar::<_, String>("SELECT value FROM settings WHERE key='ai_video_enabled'")
            .fetch_optional(db)
            .await?
            .as_deref()
            == Some("true"),
    )
}

pub async fn get(State(app): State<Studio>) -> Result<Json<Value>> {
    let mut db = app.db.acquire().await?;
    let at = nightly(&mut db).await?.format("%H:%M").to_string();
    let limit: u32 = query_scalar(
        "SELECT CAST(value AS INTEGER) FROM settings WHERE key='review_backlog_limit'",
    )
    .fetch_one(&mut *db)
    .await?;
    drop(db);
    let ai = ai_enabled(&app.db).await?;
    let enabled = |name| env::var(name).is_ok_and(|v| !v.trim().is_empty());
    Ok(Json(
        json!({"aiVideoEnabled":ai,"nightlyAt":at, "reviewBacklogLimit":limit,"storageBackend":"local",
        "providers":{"elevenLabs":enabled("ELEVENLABS_API_KEY"),"higgsfield":enabled("HIGGSFIELD_API_KEY"),"minimax":enabled("MINIMAX_API_KEY")}}),
    ))
}

pub async fn update(State(app): State<Studio>, Json(input): Json<Changes>) -> Result<Json<Value>> {
    let mut tx = app.write().await?;
    if let Some(at) = input.nightly_at {
        parse_time(&at)?;
        query("INSERT INTO settings(key,value) VALUES ('nightly_at',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
            .bind(at).execute(&mut *tx).await?;
    }
    if let Some(limit) = input.review_backlog_limit {
        if limit == 0 {
            return Err(bad("The review backlog limit must be positive"));
        }
        query("UPDATE settings SET value=? WHERE key='review_backlog_limit'")
            .bind(limit.to_string())
            .execute(&mut *tx)
            .await?;
    }
    if let Some(enabled) = input.ai_video_enabled {
        query("INSERT INTO settings(key,value) VALUES ('ai_video_enabled',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
            .bind(enabled.to_string()).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    get(State(app)).await
}
