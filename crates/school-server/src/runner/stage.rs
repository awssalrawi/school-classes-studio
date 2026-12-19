use super::{
    Work,
    pages::{Executor, Transcript},
};
use anyhow::{Context, Result, ensure};
use school_core::{domain::ItemKind, storage::Storage};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{query, query_scalar};
use std::{path::Path, time::Duration};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Claude,
    Provider,
    Engine,
    Runner,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Stage {
    kind: Kind,
    agent: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    timeout_sec: u32,
    blender_timeout_sec: Option<u32>,
    // Optional diagnostic fixture for exercising the two-pass QA policy.
    #[serde(default)]
    stub_qa_warnings: Vec<String>,
}

pub(super) struct Completed {
    pub files: Vec<String>,
    pub warnings: Vec<String>,
    pub real: bool,
    pub corrected: bool,
}

impl Stage {
    fn load(root: &Path, name: &str, kind: ItemKind) -> Result<(Self, String)> {
        Self::load_with(root, name, kind, |key| std::env::var_os(key))
    }

    fn load_with(
        root: &Path,
        name: &str,
        kind: ItemKind,
        lookup: impl FnOnce(&str) -> Option<std::ffi::OsString>,
    ) -> Result<(Self, String)> {
        let source = std::fs::read_to_string(root.join(name).join("stage.toml"))?;
        let page = super::page_name(kind);
        let source = source.replace("{page}", page);
        let mut stage: Self = toml::from_str(&source)?;
        if name == "render" && stage.agent == "blender" {
            stage.timeout_sec = stage
                .blender_timeout_sec
                .context("Missing Blender timeout")?;
        }
        let key = format!(
            "STAGE_TIMEOUT_{}",
            name.to_ascii_uppercase().replace('-', "_")
        );
        if let Some(value) = lookup(&key) {
            stage.timeout_sec = value
                .to_str()
                .and_then(|v| v.parse().ok())
                .filter(|n| *n > 0)
                .with_context(|| format!("{key} must be a positive number of seconds"))?;
        }
        ensure!(
            !stage.agent.trim().is_empty() && stage.timeout_sec > 0 && !stage.outputs.is_empty(),
            "Invalid stage definition"
        );
        for file in stage.inputs.iter().chain(&stage.outputs) {
            ensure!(
                file.split('/')
                    .all(|s| !matches!(s, "" | "." | "..") && !s.contains(['\\', ':'])),
                "Invalid stage path"
            );
        }
        Ok((stage, source))
    }
}

impl Work<'_> {
    fn digest(&self, prefix: &str, files: &[String]) -> Result<String> {
        let mut hash = Sha256::new();
        for file in files {
            let bytes = self.app.storage.get(&format!("{prefix}/{file}"))?;
            ensure!(!bytes.is_empty(), "Empty {file}");
            if file.ends_with(".json") {
                let value: Value = serde_json::from_slice(&bytes)?;
                ensure!(value.is_object(), "Invalid JSON object in {file}");
            }
            hash.update(file.as_bytes());
            hash.update(Sha256::digest(bytes));
        }
        use std::fmt::Write;
        let mut digest = String::with_capacity(64);
        for byte in hash.finalize() {
            write!(digest, "{byte:02x}")?;
        }
        Ok(digest)
    }

    async fn checkpoint(
        &self,
        prefix: &str,
        name: &str,
        stage: &Stage,
        input: Option<&str>,
    ) -> Result<Option<(Vec<String>, bool)>> {
        let log: Option<String> = query_scalar(
            "SELECT log_key FROM jobs WHERE run_key=? AND stage=? AND status='done'
                AND log_key IS NOT NULL ORDER BY id DESC LIMIT 1",
        )
        .bind(prefix)
        .bind(name)
        .fetch_optional(&self.app.db)
        .await?;
        let Some(log) = log else { return Ok(None) };
        let Ok(bytes) = self.app.storage.get(&log) else {
            return Ok(None);
        };
        let Ok(data) = serde_json::from_slice::<Value>(&bytes) else {
            return Ok(None);
        };
        if input.is_some_and(|s| data["input"] != s) {
            return Ok(None);
        }
        let Ok(digest) = self.digest(prefix, &stage.outputs) else {
            return Ok(None);
        };
        if data["output"] != digest {
            return Ok(None);
        }
        Ok(serde_json::from_value(data["warnings"].clone())
            .ok()
            .map(|warnings| (warnings, data["corrected"] == true)))
    }

    async fn stub(
        &self,
        job: u32,
        name: &str,
        stage: &Stage,
        payload: Option<&Value>,
    ) -> Result<Vec<String>> {
        let half = self.pipeline.delay / 2;
        tokio::time::sleep(half).await;
        query("UPDATE jobs SET percent=50 WHERE id=?")
            .bind(job)
            .execute(&self.app.db)
            .await?;
        self.app
            .events
            .emit("progress", self.class, Some(self.item), name, 50, "active");
        tokio::time::sleep(self.pipeline.delay - half).await;
        let kind = match stage.kind {
            Kind::Claude => "claude",
            Kind::Provider => "provider",
            Kind::Engine => "engine",
            Kind::Runner => "runner",
        };
        let mut receipt = json!({"stub":true,"itemId":self.item,"version":self.version,"stage":name,"kind":kind,"agent":stage.agent});
        if matches!(name, "qa" | "criteria-check" | "page-check") {
            receipt["passed"] = json!(stage.stub_qa_warnings.is_empty());
            receipt["warnings"] = json!(stage.stub_qa_warnings);
        }
        for file in &stage.outputs {
            let data = if file.ends_with(".json") {
                serde_json::to_vec(payload.unwrap_or(&receipt))?
            } else if file.ends_with(".html") {
                format!(
                    "<!doctype html><title>Stub</title><p>Stub page for item {}, version {}</p>",
                    self.item, self.version
                )
                .into_bytes()
            } else {
                format!("STUB {name} item {} version {}\n", self.item, self.version).into_bytes()
            };
            self.save(file, &data)?;
        }
        Ok(stage.stub_qa_warnings.clone())
    }

    pub(super) async fn stage(
        &self,
        name: &str,
        copy: Option<&str>,
        payload: Option<&Value>,
    ) -> Result<Completed> {
        let executor = Executor::select(self, name);
        let real = executor != Executor::Stub;
        let force = real && payload.is_some();
        for attempt in 1..=2 {
            let mut transcript = Transcript::default();
            let definition = Stage::load(&self.pipeline.root, name, self.kind).and_then(
                |(mut stage, source)| {
                    if executor == Executor::Video {
                        self.video_files(name, &mut stage.inputs, &mut stage.outputs)?;
                    }
                    let inputs = self.digest(&self.prefix, &stage.inputs)?;
                    Ok((stage, format!("{executor:?}\n{source}\n{inputs}")))
                },
            );
            if attempt == 1
                && !force
                && let Ok((stage, input)) = &definition
                && let Some((warnings, corrected)) = self
                    .checkpoint(&self.prefix, name, stage, Some(input))
                    .await?
            {
                self.app.events.emit(
                    "progress",
                    self.class,
                    Some(self.item),
                    name,
                    100,
                    "resumed",
                );
                return Ok(Completed {
                    real,
                    corrected,
                    files: stage.outputs.clone(),
                    warnings,
                });
            }
            let log = format!("logs/{name}-{}.json", Uuid::new_v4());
            let job: u32 = query_scalar(
                "INSERT INTO jobs(item_id,stage,status,started_at,log_key,run_key)
                VALUES(?,?,'active',CURRENT_TIMESTAMP,?,?) RETURNING id",
            )
            .bind(self.item)
            .bind(name)
            .bind(self.key(&log))
            .bind(&self.prefix)
            .fetch_one(&self.app.db)
            .await?;
            self.app.events.emit(
                "progress",
                self.class,
                Some(self.item),
                name,
                0,
                if copy.is_some() { "copying" } else { "active" },
            );
            let timeout_sec = definition.as_ref().ok().map(|(s, _)| s.timeout_sec);
            let (input, files, result) = match definition {
                Ok((stage, input)) => {
                    let run = async {
                        let warnings = if let Some(old) = copy {
                            let (warnings, _) = self
                                .checkpoint(old, name, &stage, None)
                                .await?
                                .context("Invalid previous stage outputs")?;
                            for file in &stage.outputs {
                                self.save(file, &self.app.storage.get(&format!("{old}/{file}"))?)?;
                            }
                            warnings
                        } else if executor == Executor::Video {
                            self.video_stage(
                                name,
                                &stage.agent,
                                &stage.inputs,
                                &stage.outputs,
                                payload,
                                &mut transcript,
                            )
                            .await?
                        } else if real {
                            self.run_page_stage(
                                executor,
                                &stage.agent,
                                &stage.inputs,
                                payload,
                                &mut transcript,
                            )
                            .await?
                        } else {
                            self.stub(job, name, &stage, payload).await?
                        };
                        let digest = self.digest(&self.prefix, &stage.outputs)?;
                        Ok::<_, anyhow::Error>((warnings, digest))
                    };
                    let result =
                        tokio::time::timeout(Duration::from_secs(stage.timeout_sec.into()), run)
                            .await
                            .context("Stage timed out")
                            .and_then(|r| r);
                    (input, stage.outputs, result)
                }
                Err(e) => (String::new(), vec![], Err(e)),
            };
            let (outcome, warnings, output) = match result {
                Ok((warnings, digest))
                    if !real && attempt == 1 && !warnings.is_empty() && copy.is_none() =>
                {
                    (
                        Err(anyhow::anyhow!("QA requested one automatic fix")),
                        warnings,
                        digest,
                    )
                }
                Ok((warnings, digest)) => (Ok(()), warnings, digest),
                Err(e) => (Err(e), vec![], String::new()),
            };
            let status = if outcome.is_ok() { "done" } else { "failed" };
            let corrected =
                (executor == Executor::Writer || matches!(name, "script" | "route")) && force;
            let record = json!({"stage":name,"attempt":attempt,"status":status,"copied":copy.is_some(),
                "executor":format!("{executor:?}"),"corrected":corrected,"timeoutSec":timeout_sec,
                "stdout":String::from_utf8_lossy(&transcript.stdout),"stderr":String::from_utf8_lossy(&transcript.stderr),
                "input":input,"output":output,"warnings":warnings,"error":outcome.as_ref().err().map(ToString::to_string)});
            let saved = self.save(&log, &serde_json::to_vec(&record)?);
            let outcome = outcome.and(saved);
            let (status, percent) = if outcome.is_ok() {
                ("done", 100)
            } else {
                ("failed", 0)
            };
            query("UPDATE jobs SET status=?,percent=?,finished_at=CURRENT_TIMESTAMP WHERE id=?")
                .bind(status)
                .bind(percent)
                .bind(job)
                .execute(&self.app.db)
                .await?;
            self.app.events.emit(
                "progress",
                self.class,
                Some(self.item),
                name,
                percent,
                status,
            );
            if attempt == 2 || outcome.is_ok() {
                outcome?;
                return Ok(Completed {
                    files,
                    warnings,
                    corrected,
                    real,
                });
            }
        }
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stage_timeout_defaults_and_overrides() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pipeline");
        for (name, seconds) in [
            ("context", 120),
            ("publish", 120),
            ("page-check", 120),
            ("script", 900),
            ("criteria-check", 900),
            ("route", 900),
            ("feedback-triage", 900),
            ("scene-specs", 1800),
            ("lesson-page-writer", 1800),
            ("practice-writer", 1800),
            ("review-writer", 1800),
            ("voice", 900),
            ("build-scenes", 1800),
            ("render", 3600),
            ("assemble", 900),
            ("render-page", 900),
            ("qa", 900),
        ] {
            assert_eq!(
                Stage::load_with(&root, name, ItemKind::Video, |_| None)
                    .unwrap()
                    .0
                    .timeout_sec,
                seconds,
                "{name}"
            );
        }
        let check = |v: &str| {
            Stage::load_with(&root, "page-check", ItemKind::Video, |k| {
                assert_eq!(k, "STAGE_TIMEOUT_PAGE_CHECK");
                Some(v.into())
            })
        };
        assert_eq!(check("300").unwrap().0.timeout_sec, 300);
        assert!(check("0").is_err());
        assert!(check("-1").is_err());
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("render")).unwrap();
        std::fs::write(
            tmp.path().join("render/stage.toml"),
            std::fs::read_to_string(root.join("render/stage.toml"))
                .unwrap()
                .replace("hyperframes", "blender"),
        )
        .unwrap();
        let render = |v: Option<&str>| {
            Stage::load_with(tmp.path(), "render", ItemKind::Video, |_| v.map(Into::into))
                .unwrap()
                .0
                .timeout_sec
        };
        assert_eq!(render(None), 10800);
        assert_eq!(render(Some("77")), 77);
    }
}
