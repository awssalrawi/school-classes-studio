//! Shared wire types. Field names are camelCase and enum values use snake_case.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Intermediate,
    Preparatory,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub id: u32,
    pub stage: Stage,
    pub number: u8,
    pub name_ar: String,
    pub name_en: String,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum BranchKind {
    General,
    Scientific,
    Literary,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub id: u32,
    pub grade_id: u32,
    pub kind: BranchKind,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ClassStatus {
    Draft,
    Ready,
    Running,
    Paused,
    Complete,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Class {
    pub id: u32,
    pub branch_id: u32,
    pub subject_name_ar: String,
    pub subject_name_en: String,
    pub language: String,
    pub color: String,
    pub status: ClassStatus,
    pub created_at: String,
    pub started_at: Option<String>,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub ingest_status: JobStatus,
    pub id: u32,
    pub class_id: u32,
    pub title: String,
    pub storage_key: String,
    pub pages: Option<u32>,
    pub uploaded_at: String,
    #[sqlx(rename = "structure_json", json(nullable))]
    pub structure: Option<BookStructure>,
}

/// A book outline is a JSON array of root headings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
pub struct BookStructure(pub Vec<Heading>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Heading {
    pub level: u32,
    pub title: String,
    pub page_start: u32,
    pub page_end: u32,
    pub children: Vec<Heading>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct BookRef {
    pub book_id: u32,
    pub page_start: u32,
    pub page_end: u32,
    pub heading_path: Vec<String>,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Draft,
    Approved,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct CurriculumPlan {
    pub id: u32,
    pub class_id: u32,
    pub version: u32,
    pub status: PlanStatus,
    pub created_at: String,
    pub approved_at: Option<String>,
    #[sqlx(skip)]
    pub chapters: Vec<Chapter>,
    #[sqlx(skip)]
    #[serde(default)]
    pub skipped_ranges: Vec<PageRange>,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub id: u32,
    #[sqlx(rename = "ord")]
    pub order: u32,
    pub title: String,
    #[sqlx(skip)]
    pub parts: Vec<Part>,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub id: u32,
    #[sqlx(rename = "ord")]
    pub order: u32,
    pub title: String,
    #[sqlx(skip)]
    pub items: Vec<Item>,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Video,
    Practice,
    ChapterReview,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ItemStatus {
    Queued,
    Active,
    Done,
    Failed,
    InReview,
    ChangesRequested,
}

/// The numeric revision of the video criteria, e.g. 1 for v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS, sqlx::Type)]
#[sqlx(transparent)]
pub struct CriteriaVersion(pub u32);

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u32,
    #[sqlx(rename = "ord")]
    pub order: u32,
    pub kind: ItemKind,
    pub title: String,
    pub goal: String,
    #[sqlx(rename = "book_refs_json", json)]
    pub book_refs: Vec<BookRef>,
    pub status: ItemStatus,
    pub scheduled_for: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub attempts: u32,
    pub current_version_id: Option<u32>,
    pub criteria_version: Option<CriteriaVersion>,
    // Storage keys of published files.
    #[sqlx(rename = "outputs_json", json)]
    pub outputs: Vec<String>,
    pub error: Option<String>,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Active,
    Done,
    Failed,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct StageProgress {
    pub stage: String,
    pub status: JobStatus,
    #[schemars(range(max = 100))]
    pub percent: u8,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: u32,
    pub item_id: u32,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub progress: StageProgress,
    pub log_key: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum VersionReason {
    First,
    Revision,
    Retry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct QaSummary {
    #[serde(default)]
    pub warnings: Vec<String>,
    pub passed: Option<bool>,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ItemVersion {
    pub id: u32,
    pub item_id: u32,
    pub version: u32,
    pub reason: VersionReason,
    #[sqlx(rename = "outputs_json", json)]
    pub outputs: Vec<String>,
    pub criteria_version: Option<CriteriaVersion>,
    #[sqlx(rename = "qa_json", json)]
    pub qa: QaSummary,
    pub created_at: String,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    Approve,
    RequestChanges,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: u32,
    #[sqlx(rename = "item_version_id")]
    pub version_id: u32,
    pub decision: ReviewDecision,
    #[sqlx(skip)]
    pub notes: Vec<ReviewNote>,
    pub created_at: String,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewNote {
    pub id: u32,
    pub review_id: u32,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub note: ReviewNoteInput,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewNoteInput {
    pub text: String,
    #[schemars(range(min = 0))]
    pub at_sec: Option<f64>,
    pub section: Option<String>,
    #[serde(default)]
    pub apply_to_all: bool,
}

#[derive(sqlx::Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Pending,
    Accepted,
    Rejected,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct CriteriaProposal {
    pub id: u32,
    pub review_note_id: u32,
    pub proposed_text: String,
    pub rule_id: Option<String>,
    pub status: ProposalStatus,
    pub created_at: String,
    pub decided_at: Option<String>,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub plan_id: u32,
    pub book_id: u32,
    pub page_start: u32,
    pub page_end: u32,
    #[sqlx(json)]
    pub heading_path: Vec<String>,
    #[sqlx(rename = "item_ids_json", json)]
    pub item_ids: Vec<u32>,
    pub skipped: bool,
}

#[derive(sqlx::FromRow, Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PageRange {
    pub book_id: u32,
    pub page_start: u32,
    pub page_end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct CoverageReport {
    pub coverage: Vec<Coverage>,
    pub uncovered: Vec<PageRange>,
    pub unknown_books: Vec<u32>,
    pub complete: bool,
}
