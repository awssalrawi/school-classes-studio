//! MiniMax text-to-video. Only the clip prompt goes to the provider.
use super::Work;
use anyhow::{Context, Result, ensure};
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};

const API: &str = "https://api.minimax.io/v1";

pub(super) async fn enabled(work: &Work<'_>) -> Result<bool> {
    Ok(crate::settings::ai_enabled(&work.app.db).await?
        && std::env::var("MINIMAX_API_KEY").is_ok_and(|k| !k.trim().is_empty()))
}

async fn response(request: RequestBuilder) -> Result<Value> {
    let value: Value = request.send().await?.error_for_status()?.json().await?;
    ensure!(
        value["base_resp"]["status_code"] == 0,
        "MiniMax request failed"
    );
    Ok(value)
}

struct Provider<'a> {
    client: Client,
    base: &'a str,
    key: String,
}
impl Provider<'_> {
    async fn submit(&self, prompt: &str) -> Result<String> {
        let body =
            json!({"model":"MiniMax-Hailuo-2.3","duration":6,"resolution":"1080P","prompt":prompt});
        let result = response(
            self.client
                .post(format!("{}/video_generation", self.base))
                .bearer_auth(&self.key)
                .json(&body),
        )
        .await?;
        Ok(result["task_id"]
            .as_str()
            .context("Missing MiniMax task")?
            .to_owned())
    }
    async fn poll(&self, task: &str) -> Result<Option<String>> {
        let get = |path: &str| {
            self.client
                .get(format!("{}/{path}", self.base))
                .bearer_auth(&self.key)
        };
        let result = response(get("query/video_generation").query(&[("task_id", task)])).await?;
        match result["status"].as_str() {
            Some("Preparing" | "Queueing" | "Processing") => Ok(None),
            Some("Success") => {
                let file = result["file_id"].as_str().context("Missing MiniMax file")?;
                let data = response(get("files/retrieve").query(&[("file_id", file)])).await?;
                let url = data["file"]["download_url"]
                    .as_str()
                    .context("Missing clip URL")?;
                ensure!(url.starts_with("https://"), "Expected HTTPS clip");
                Ok(Some(url.to_owned()))
            }
            _ => anyhow::bail!("MiniMax generation failed"),
        }
    }
}

pub(super) async fn generate(work: &Work<'_>, prompt: &str, dest: &Path) -> Result<()> {
    ensure!(
        enabled(work).await?,
        "AI video is disabled or MiniMax is unconfigured"
    );
    let api = Provider {
        client: Client::builder()
            .timeout(Duration::from_secs(120))
            .build()?,
        base: API,
        key: std::env::var("MINIMAX_API_KEY")?,
    };
    // A stage retry should poll the original paid task, even after a restart.
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    let hash = URL_SAFE_NO_PAD.encode(Sha256::digest(prompt.as_bytes()));
    let path = format!("aivideo/{hash}.json");
    let task = if let Ok(saved) = work.read_json(&path) {
        saved["task"].as_str().context("Invalid task")?.to_owned()
    } else {
        let id = api.submit(prompt).await?;
        work.save(&path, &serde_json::to_vec(&json!({"task":id}))?)?;
        id
    };
    loop {
        ensure!(enabled(work).await?, "AI video disabled");
        if let Some(url) = api.poll(&task).await? {
            // Signed CDN URLs must never receive the API credential or enter job logs.
            let mut res = api
                .client
                .get(url)
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|e| e.without_url())?;
            let mut file = std::fs::File::create(dest)?;
            let mut count = 0;
            while let Some(chunk) = res.chunk().await.map_err(|e| e.without_url())? {
                count += chunk.len();
                ensure!(count <= 128 * 1024 * 1024, "Oversized AI clip");
                std::io::Write::write_all(&mut file, &chunk)?;
            }
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json, Router,
        extract::Query,
        http::HeaderMap,
        routing::{get, post},
    };
    use std::collections::HashMap;

    #[tokio::test]
    async fn submits_polls_and_resolves_clip_without_paid_calls() -> Result<()> {
        let app=Router::new()
            .route("/video_generation",post(|headers:HeaderMap,Json(body):Json<Value>|async move{
                assert_eq!(headers["authorization"],"Bearer fixture");
                assert_eq!(body["duration"],6);
                assert_eq!(body["prompt"],"A stream");
                Json(json!({"base_resp":{"status_code":0},"task_id":"42"}))
            }))
            .route("/query/video_generation",get(|Query(q):Query<HashMap<String,String>>|async move{
                let status=match q["task_id"].as_str(){"42"=>"Success","43"=>"Processing",_=>"Fail"};
                Json(json!({"base_resp":{"status_code":0},"status":status,"file_id":"7"}))
            }))
            .route("/files/retrieve",get(|Query(q):Query<HashMap<String,String>>|async move{
                assert_eq!(q["file_id"],"7");
                Json(json!({"base_resp":{"status_code":0},"file":{"download_url":"https://example.invalid/clip"}}))
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let api = Provider {
            client: Client::new(),
            base: &base,
            key: "fixture".into(),
        };
        let id = api.submit("A stream").await?;
        assert!(api.poll("43").await?.is_none());
        assert!(api.poll("44").await.is_err());
        assert_eq!(
            api.poll(&id).await?.as_deref(),
            Some("https://example.invalid/clip")
        );
        server.abort();
        Ok(())
    }
}
