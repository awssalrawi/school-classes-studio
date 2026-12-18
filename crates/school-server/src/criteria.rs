use std::{io::Write, path::Path as FilePath};

use axum::extract::{Path, State};
use chrono::Local;
use pulldown_cmark::{Parser, html};
use school_core::domain::CriteriaProposal;
use serde::Deserialize;
use sqlx::query_as;

use crate::{Json, Result, Studio, Value, conflict, json, nonempty};

pub fn version(markdown: &str) -> Result<u32> {
    markdown
        .strip_prefix("# Video Criteria (v")
        .and_then(|s| s.split_once(','))
        .and_then(|(v, _)| v.parse().ok())
        .ok_or_else(|| conflict("Missing criteria version"))
}

pub async fn get(State(app): State<Studio>) -> Result<Json<Value>> {
    let text = tokio::fs::read_to_string(app.criteria.as_ref()).await?;
    let mut rendered = String::new();
    html::push_html(&mut rendered, Parser::new(&text));
    let log = text
        .split_once("## Feedback log")
        .map(|(_, log)| log.trim())
        .unwrap_or_default();
    Ok(Json(
        json!({"version":version(&text)?,"html":rendered,"feedbackLog":log}),
    ))
}

pub async fn pending(State(app): State<Studio>) -> Result<Json<Vec<CriteriaProposal>>> {
    Ok(Json(
        query_as("SELECT * FROM criteria_proposals WHERE status='pending' ORDER BY id")
            .fetch_all(&app.db)
            .await?,
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Accept,
    Reject,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionInput {
    decision: Decision,
    edited_text: Option<String>,
}

// A note is plain text, never executable Markdown or a new section.
fn plain(text: &str) -> String {
    let mut result = String::new();
    for ch in text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
    {
        if "\\`*_{}[]()<>#!|~".contains(ch) {
            result.push('\\');
        }
        result.push(ch);
    }
    result
}

fn amended(original: &str, item: u32, note: &str, rule: &str) -> Result<(String, String)> {
    let next = version(original)? + 1;
    let date = Local::now().date_naive();
    let (_, body) = original
        .split_once('\n')
        .ok_or_else(|| conflict("Missing criteria body"))?;
    let (rules, log) = body
        .split_once("\n---\n\n## Feedback log\n")
        .ok_or_else(|| conflict("Missing feedback log"))?;
    let (intro, entries) = log
        .split_once("\n\n")
        .ok_or_else(|| conflict("Missing feedback entries"))?;
    let id = format!("U{next}");
    let section = if rules.contains("## U. User-approved rules") {
        ""
    } else {
        "\n\n## U. User-approved rules"
    };
    let text = format!(
        "# Video Criteria (v{next}, {date})\n{}{section}\n- **{id}** {}\n\n---\n\n## Feedback log\n{intro}\n\n- {date} · item {item} · {} · {id} added (v{next})\n{entries}",
        rules.trim_end(),
        plain(rule),
        plain(note)
    );
    Ok((text, id))
}

fn replace(path: &FilePath, text: &str) -> std::io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(FilePath::new(".")))?;
    tmp.as_file()
        .set_permissions(path.metadata()?.permissions())?;
    tmp.write_all(text.as_bytes())?;
    tmp.persist(path)?;
    Ok(())
}

pub async fn decide(
    State(app): State<Studio>,
    Path(id): Path<u32>,
    Json(input): Json<DecisionInput>,
) -> Result<Json<CriteriaProposal>> {
    let mut tx = app.write().await?;
    let (status, text, note, item): (String, String, String, u32) = query_as(
        "SELECT p.status,p.proposed_text,n.text,v.item_id FROM criteria_proposals p
         JOIN review_notes n ON n.id=p.review_note_id JOIN reviews r ON r.id=n.review_id
         JOIN item_versions v ON v.id=r.item_version_id WHERE p.id=?",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if status != "pending" {
        return Err(conflict("Proposal already decided"));
    }
    let path = app.criteria.as_ref();
    let mut change = None;
    let (status, rule_id, text) = match input.decision {
        Decision::Reject => ("rejected", None, text),
        Decision::Accept => {
            let text = input.edited_text.unwrap_or(text);
            let original = tokio::fs::read_to_string(path).await?;
            let (new, rule) = amended(&original, item, &note, nonempty(&text)?)?;
            change = Some((original, new));
            ("accepted", Some(rule), text)
        }
    };
    let row = query_as("UPDATE criteria_proposals SET status=?,rule_id=?,proposed_text=?,decided_at=CURRENT_TIMESTAMP WHERE id=? RETURNING *")
        .bind(status).bind(rule_id).bind(text).bind(id).fetch_one(&mut *tx).await?;
    if let Some((_, new)) = &change {
        replace(path, new)?;
    }
    if let Err(error) = tx.commit().await {
        if let Some((original, _)) = change {
            replace(path, &original)?;
        }
        return Err(error.into());
    }
    Ok(Json(row))
}
