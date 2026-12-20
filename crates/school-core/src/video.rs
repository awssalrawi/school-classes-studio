//! JSON contracts exchanged with video agents. Slots have a second, kit-specific schema.
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
#[derive(Deserialize, JsonSchema)]
pub struct VideoScript {
    pub lines: Vec<ScriptLine>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScriptLine {
    pub id: String,
    pub text: String,
    pub tts: String,
    pub target_sec: f64,
    pub beat: String,
    pub visual: String,
    pub on_screen_text: Option<String>,
    pub pages: Vec<u32>,
    /// Silence after the line, for thinking or looking. Defaults to the voice file's `pauseSec`.
    #[schemars(range(min = 0, max = 1.5))]
    pub pause_sec: Option<f64>,
}
#[derive(Deserialize, JsonSchema)]
pub struct VideoRoute {
    pub scenes: Vec<RouteScene>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteScene {
    pub template_id: String,
    pub lines: Vec<String>,
    pub slots: BTreeMap<String, Value>,
    pub engine: Option<String>,
    pub reason: Option<String>,
}
#[derive(Deserialize, JsonSchema)]
pub struct SceneSpec {
    #[schemars(length(min = 1))]
    pub elements: Vec<SceneElement>,
    pub timeline: Vec<Value>,
}
#[derive(Deserialize, JsonSchema)]
pub struct SceneElement {
    pub text: String,
    #[schemars(range(min = 0.05, max = 0.95))]
    pub x: f64,
    #[schemars(range(min = 0.05, max = 0.87))]
    pub y: f64,
    #[schemars(range(min = 0))]
    pub start: f64,
    #[schemars(range(min = 0.01))]
    pub duration: f64,
}
#[derive(Deserialize, JsonSchema)]
pub struct VideoCheck {
    pub pass: bool,
    pub rules: Vec<CheckRule>,
}
#[derive(Deserialize, JsonSchema)]
pub struct CheckRule {
    pub id: String,
    pub pass: bool,
    pub note: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RevisionPlan {
    pub rerun_from: String,
    pub stages: Vec<String>,
    pub instructions: BTreeMap<String, Value>,
    pub proposals: Option<Vec<RuleProposal>>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RuleProposal {
    pub note_id: u32,
    pub rule_text: String,
    pub section: String,
    pub replaces_rule_id: Option<String>,
}
