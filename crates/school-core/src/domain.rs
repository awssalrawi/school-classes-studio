//! Shared wire types. Field names are camelCase and enum values use snake_case.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Intermediate,
    Preparatory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub id: u32,
    pub stage: Stage,
    pub number: u8,
    pub name_ar: String,
    pub name_en: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum BranchKind {
    General,
    Scientific,
    Literary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub id: u32,
    pub grade_id: u32,
    pub kind: BranchKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ClassStatus {
    Draft,
    Ready,
    Running,
    Paused,
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: u32,
    pub class_id: u32,
    pub title: String,
    pub storage_key: String,
    pub pages: Option<u32>,
    pub uploaded_at: String,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Draft,
    Approved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct CurriculumPlan {
    pub id: u32,
    pub class_id: u32,
    pub version: u32,
    pub status: PlanStatus,
    pub created_at: String,
    pub approved_at: Option<String>,
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub id: u32,
    pub order: u32,
    pub title: String,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub id: u32,
    pub order: u32,
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Video,
    Practice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ItemStatus {
    Queued,
    Active,
    Done,
    Failed,
    NeedsReview,
}

/// The numeric revision of the video criteria, e.g. 1 for v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
pub struct CriteriaVersion(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u32,
    pub order: u32,
    pub kind: ItemKind,
    pub title: String,
    pub goal: String,
    pub book_refs: Vec<BookRef>,
    pub status: ItemStatus,
    pub scheduled_for: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub attempts: u32,
    pub criteria_version: Option<CriteriaVersion>,
    // Storage keys of published files.
    pub outputs: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Active,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct StageProgress {
    pub stage: String,
    pub status: JobStatus,
    #[schemars(range(max = 100))]
    pub percent: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: u32,
    pub item_id: u32,
    #[serde(flatten)]
    pub progress: StageProgress,
    pub log_key: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Feedback {
    pub id: u32,
    pub item_id: u32,
    pub text: String,
    pub created_at: String,
    pub applied_rule: Option<String>,
}
