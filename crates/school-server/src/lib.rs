//! Local Studio API. Mutations use immediate SQLite transactions to serialize state transitions.
mod classes;
mod criteria;
mod events;
mod ingest;
mod media;
mod planner;
mod plans;
mod reviews;
mod runner;
mod scheduler;
mod settings;

use std::{io, path::PathBuf, sync::Arc};

use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use school_core::storage::LocalStorage;
use serde_json::{Value, json};
use sqlx::{Sqlite, SqlitePool, Transaction};

#[derive(Clone)]
pub struct Studio {
    db: SqlitePool,
    storage: Arc<LocalStorage>,
    criteria: Arc<PathBuf>,
    events: events::Events,
    ingest: Arc<tokio::sync::Notify>,
    pipeline: Option<Arc<runner::Pipeline>>,
    serial: Arc<tokio::sync::Mutex<()>>,
}

impl Studio {
    pub fn new(db: SqlitePool, storage: LocalStorage, criteria: impl Into<PathBuf>) -> Self {
        Self {
            db,
            storage: Arc::new(storage),
            criteria: Arc::new(criteria.into()),
            events: events::Events::default(),
            ingest: Default::default(),
            pipeline: None,
            serial: Default::default(),
        }
    }

    async fn write(&self) -> Result<Transaction<'static, Sqlite>> {
        Ok(self.db.begin_with("BEGIN IMMEDIATE").await?)
    }

    pub fn router(self) -> Router {
        let api = Router::new()
            .route("/school", get(classes::school))
            .route("/classes", post(classes::create))
            .route(
                "/classes/{id}",
                get(classes::get)
                    .patch(classes::edit)
                    .delete(classes::delete),
            )
            .route(
                "/classes/{id}/books",
                get(classes::books)
                    .post(classes::upload)
                    .layer(DefaultBodyLimit::max(128 * 1024 * 1024)),
            )
            .route(
                "/classes/{id}/plan",
                get(plans::get).put(plans::save).patch(plans::edit_queue),
            )
            .route("/classes/{id}/coverage", get(plans::coverage))
            .route("/classes/{id}/plan/approve", post(plans::approve))
            .route("/classes/{id}/start", post(plans::start))
            .route("/classes/{id}/run-next", post(reviews::run_next))
            .route("/items/{id}", get(reviews::item))
            .route("/items/{id}/versions", get(reviews::versions))
            .route("/items/{id}/retry", post(reviews::retry))
            .route("/items/{id}/approve", post(reviews::approve))
            .route(
                "/items/{id}/request-changes",
                post(reviews::request_changes),
            )
            .route("/items/{id}/regenerate-now", post(reviews::regenerate))
            .route("/reviews/inbox", get(reviews::inbox))
            .route("/criteria", get(criteria::get))
            .route("/criteria/proposals", get(criteria::pending))
            .route("/criteria/proposals/{id}", post(criteria::decide))
            .route("/settings", get(settings::get).put(settings::update))
            .route("/events", get(events::subscribe))
            .route("/activity", get(events::activity))
            .fallback(|| async { missing() })
            .layer(axum::middleware::map_response(json_errors));
        Router::new()
            .nest("/api", api)
            .route("/media/{*key}", get(media::serve))
            .with_state(self)
    }
}

// Keep extractor rejections (bad JSON, path IDs, etc.) in the same error envelope.
async fn json_errors(response: Response) -> Response {
    let status = response.status();
    if status.is_client_error()
        && !response
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .is_some_and(|value| value == "application/json")
    {
        return ApiError(
            status,
            status.canonical_reason().unwrap_or("Invalid request"),
        )
        .into_response();
    }
    response
}

type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug)]
struct ApiError(StatusCode, &'static str);

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.1)
    }
}
impl std::error::Error for ApiError {}

fn bad(message: &'static str) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, message)
}
fn conflict(message: &'static str) -> ApiError {
    ApiError(StatusCode::CONFLICT, message)
}
fn missing() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "Resource not found")
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        match error {
            sqlx::Error::RowNotFound => missing(),
            sqlx::Error::Database(e) if e.is_unique_violation() => conflict("Duplicate record"),
            sqlx::Error::Database(e) if e.is_foreign_key_violation() || e.is_check_violation() => {
                bad("Invalid reference or value")
            }
            other => {
                eprintln!("Database operation failed: {other}");
                Self(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Database operation failed",
                )
            }
        }
    }
}

impl From<io::Error> for ApiError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound
            | io::ErrorKind::InvalidInput
            | io::ErrorKind::PermissionDenied => missing(),
            _ => {
                eprintln!("File operation failed: {error}");
                Self(StatusCode::INTERNAL_SERVER_ERROR, "File operation failed")
            }
        }
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "Worker failed"))?
}

fn nonempty(text: &str) -> Result<&str> {
    let text = text.trim();
    if text.is_empty() {
        Err(bad("Text must not be empty"))
    } else {
        Ok(text)
    }
}
