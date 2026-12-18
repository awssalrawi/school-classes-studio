//! Structured input for the lesson, practice and chapter review page writers.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub kind: PageKind,
    pub title: String,
    pub language: String,
    pub blocks: Vec<PageBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PageKind {
    Lesson,
    Practice,
    ChapterReview,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
pub struct Term {
    pub term: String,
    pub definition: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    Mcq,
    Fill,
    Short,
    Problem,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FigureSource {
    Svg {
        svg: String,
    },
    Frame {
        #[serde(rename = "atSec")]
        at_sec: f64,
    },
}

/// Stable block IDs are the targets of section-pinned review notes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PageBlock {
    Heading {
        id: String,
        text: String,
        level: u8,
    },
    Paragraph {
        id: String,
        text: String,
    },
    KeyTerms {
        id: String,
        terms: Vec<Term>,
    },
    Rule {
        id: String,
        text: String,
        formula: Option<String>,
        units: Option<String>,
    },
    Figure {
        id: String,
        source: FigureSource,
        alt: String,
    },
    WorkedExample {
        id: String,
        prompt: String,
        steps: Vec<String>,
    },
    CommonMistake {
        id: String,
        mistake: String,
        correction: String,
    },
    Summary {
        id: String,
        bullets: Vec<String>,
    },
    Question {
        id: String,
        kind: QuestionKind,
        prompt: String,
        choices: Option<Vec<String>>,
        answer: String,
        solution: Vec<String>,
        #[serde(rename = "bookPage")]
        book_page: u32,
    },
    VideoEmbed {
        id: String,
        key: String,
    },
    Callout {
        id: String,
        text: String,
    },
}
