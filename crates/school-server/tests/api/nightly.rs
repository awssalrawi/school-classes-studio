use super::*;
use chrono::NaiveDateTime;
use sqlx::{query, query_scalar};
use std::path::Path;

fn clock(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%F %R").unwrap()
}

impl TestApp {
    async fn timed() -> Self {
        let app = Self::new().await;
        app.ready().await;
        app.request("PUT", "/api/settings", json!({"nightlyAt":"21:15"}), 200)
            .await;
        query("UPDATE classes SET started_at=datetime('2030-01-01 09:00:00','utc')")
            .execute(&app.db)
            .await
            .unwrap();
        app
    }
    async fn night(&self, s: &str) {
        self.studio.run_due(clock(s)).await.unwrap();
    }
    async fn total(&self) -> i64 {
        query_scalar("SELECT count(*) FROM item_versions")
            .fetch_one(&self.db)
            .await
            .unwrap()
    }
    pub(super) fn pipeline_copy(&self) -> std::path::PathBuf {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pipeline");
        let dest = self.dir.path().join("pipeline");
        for entry in fs::read_dir(src).unwrap() {
            let entry = entry.unwrap();
            let file = entry.path().join("stage.toml");
            if file.is_file() {
                let stage = dest.join(entry.file_name());
                fs::create_dir_all(&stage).unwrap();
                fs::copy(file, stage.join("stage.toml")).unwrap();
            }
        }
        dest
    }
}

#[tokio::test]
async fn two_classes_one_slot_each_in_start_order_across_midnight_and_catchup() {
    let app = TestApp::timed().await;
    app.create().await;
    query("INSERT INTO books(class_id,title,storage_key,pages) VALUES(2,'Book','books/2/b.pdf',3)")
        .execute(&app.db)
        .await
        .unwrap();
    let mut plan = draft(3);
    for item in plan["chapters"][0]["parts"][0]["items"]
        .as_array_mut()
        .unwrap()
    {
        item["bookRefs"][0]["bookId"] = 2.into();
    }
    app.request("PUT", "/api/classes/2/plan", plan, 200).await;
    app.post("/api/classes/2/plan/approve").await;
    app.post("/api/classes/2/start").await;
    query("UPDATE classes SET started_at=datetime('2030-01-01 08:00:00','utc') WHERE id=2")
        .execute(&app.db)
        .await
        .unwrap();
    app.night("2030-01-01 21:14").await;
    assert_eq!(app.total().await, 0);
    tokio::join!(app.night("2030-01-01 21:15"), app.night("2030-01-01 21:15"));
    app.night("2030-01-02 03:00").await;
    let ids: Vec<u32> = query_scalar("SELECT item_id FROM item_versions ORDER BY id")
        .fetch_all(&app.db)
        .await
        .unwrap();
    assert_eq!(ids, [4, 1]);
    assert_eq!(
        app.get("/api/reviews/inbox")
            .await
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let stages: Vec<u32> = query_scalar("SELECT item_id FROM jobs ORDER BY id")
        .fetch_all(&app.db)
        .await
        .unwrap();
    assert_eq!(stages.windows(2).filter(|p| p[0] != p[1]).count(), 1);
    // Missing several nights catches up just the latest slot.
    app.night("2030-01-06 08:12").await;
    app.night("2030-01-06 09:00").await;
    assert_eq!(app.total().await, 4);
    let dates: Vec<String> = query_scalar("SELECT last_run_date FROM classes")
        .fetch_all(&app.db)
        .await
        .unwrap();
    assert_eq!(dates, ["2030-01-05", "2030-01-05"]);
}

#[tokio::test]
async fn revision_bypasses_guard_copies_untouched_files_and_counts_as_one_night() {
    let app = TestApp::timed().await;
    app.night("2030-01-01 21:15").await;
    app.night("2030-01-02 21:15").await;
    app.request(
        "POST",
        "/api/items/1/request-changes",
        json!({"notes":[{"text":"Timing","atSec":2}]}),
        200,
    )
    .await;
    app.request("PUT", "/api/settings", json!({"reviewBacklogLimit":1}), 200)
        .await;
    app.night("2030-01-03 21:15").await;
    let versions = app.get("/api/items/1/versions").await;
    assert_eq!(versions[1]["reason"], "revision");
    let prefixes: Vec<String> =
        query_scalar("SELECT prefix FROM pipeline_runs WHERE item_id=1 ORDER BY version")
            .fetch_all(&app.db)
            .await
            .unwrap();
    let bytes =
        |v: usize, name: &str| fs::read(app.dir.path().join(&prefixes[v]).join(name)).unwrap();
    assert_eq!(bytes(0, "script.json"), bytes(1, "script.json"));
    assert_eq!(bytes(0, "lesson.html"), bytes(1, "lesson.html"));
    assert_ne!(
        bytes(0, "voice/narration.wav"),
        bytes(1, "voice/narration.wav")
    );
    assert_ne!(bytes(0, "video.mp4"), bytes(1, "video.mp4"));
    assert_eq!(app.get("/api/items/3").await["status"], "queued");
    app.post("/api/items/1/approve").await;
    app.night("2030-01-04 21:16").await;
    assert_eq!(app.total().await, 3);
    assert_eq!(
        app.get("/api/activity").await["events"][0]["status"],
        "review_backlog"
    );
    app.post("/api/items/2/approve").await;
    app.night("2030-01-04 22:45").await;
    assert_eq!(app.total().await, 3);
    app.night("2030-01-05 21:15").await;
    assert_eq!(app.get("/api/classes/1").await["status"], "running");
    app.post("/api/items/3/approve").await;
    assert_eq!(app.get("/api/classes/1").await["status"], "complete");
}

#[tokio::test]
async fn stage_retries_then_next_night_revalidates_outputs_and_qa_can_warn() {
    let mut app = TestApp::timed().await;
    let root = app.pipeline_copy();
    app.studio = app
        .studio
        .clone()
        .with_stub_pipeline(root.clone(), Duration::ZERO);
    // Block the voice output directory to exercise actual storage failures.
    let studio = app
        .studio
        .clone()
        .with_stub_pipeline(root.clone(), Duration::from_millis(50));
    let task = tokio::spawn(async move {
        studio.run_due(clock("2030-01-01 21:15")).await.unwrap();
    });
    let prefix = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Some(s) = query_scalar::<_, String>("SELECT prefix FROM pipeline_runs")
                .fetch_optional(&app.db)
                .await
                .unwrap()
            {
                break s;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let dir = app.dir.path().join(prefix);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("voice"), "obstacle").unwrap();
    task.await.unwrap();
    let failed = app.get("/api/items/1").await;
    assert_eq!(failed["status"], "failed");
    let count = |item: &Value, name: &str| {
        item["stages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["stage"] == name)
            .count()
    };
    assert_eq!(count(&failed, "voice"), 2);
    assert_eq!(app.total().await, 0);
    fs::remove_file(dir.join("voice")).unwrap();
    fs::write(dir.join("script.json"), b"{}").unwrap();
    let qa = root.join("qa/stage.toml");
    fs::write(
        &qa,
        format!(
            "{}\nstubQaWarnings = [\"Check timing\"]\n",
            fs::read_to_string(&qa).unwrap()
        ),
    )
    .unwrap();
    app.night("2030-01-01 22:00").await;
    assert_eq!(app.total().await, 0);
    app.night("2030-01-02 21:15").await;
    let item = app.get("/api/items/1").await;
    assert_eq!(item["status"], "in_review");
    assert_eq!(item["currentVersion"]["reason"], "retry");
    assert_eq!(count(&item, "context"), 1);
    assert_eq!(count(&item, "script"), 2);
    assert_eq!(count(&item, "qa"), 2);
    assert_eq!(item["currentVersion"]["qa"]["passed"], false);
    assert_eq!(
        app.get("/api/reviews/inbox").await[0]["qaWarnings"][0],
        "Check timing"
    );
    assert_eq!(app.total().await, 1);
}

#[tokio::test]
async fn kill_server_during_stage_and_resume_without_a_second_claim() {
    let app = TestApp::timed().await;
    app.pipeline_copy();
    let root = app.dir.path();
    for path in ["apps/web/dist", "docs", "data"] {
        fs::create_dir_all(root.join(path)).unwrap();
    }
    fs::write(root.join("apps/web/dist/index.html"), "test").unwrap();
    fs::copy(
        root.join("criteria.md"),
        root.join("docs/VIDEO_CRITERIA.md"),
    )
    .unwrap();
    // A short page pipeline still uses the production two-second executor.
    query("UPDATE items SET kind='practice' WHERE id=1")
        .execute(&app.db)
        .await
        .unwrap();
    query("UPDATE classes SET started_at='2000-01-01 00:00:00'")
        .execute(&app.db)
        .await
        .unwrap();
    query("UPDATE ingest_jobs SET status='done'")
        .execute(&app.db)
        .await
        .unwrap();
    app.db.close().await;
    fs::copy(root.join("school.db"), root.join("data/school.db")).unwrap();
    let db = db::open(root.join("data/school.db")).await.unwrap();
    let launch = || {
        tokio::process::Command::new(env!("CARGO_BIN_EXE_school-server"))
            .current_dir(root)
            .env("SERVER_PORT", "0")
            .env("PIPELINE_MODE", "stub")
            .env("STORAGE_ROOT", "data")
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    };
    let mut child = launch();
    let wait_for = async |sql: &'static str| {
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                if query_scalar::<_, bool>(sql).fetch_one(&db).await.unwrap() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
        })
        .await
        .unwrap()
    };
    wait_for("SELECT EXISTS(SELECT 1 FROM jobs WHERE stage='practice-writer' AND status='active')")
        .await;
    child.kill().await.unwrap();
    let mut restarted = launch();
    wait_for("SELECT EXISTS(SELECT 1 FROM items WHERE status='in_review')").await;
    restarted.kill().await.unwrap();
    for sql in [
        "SELECT count(*) FROM jobs WHERE stage='context'",
        "SELECT count(*) FROM item_versions",
        "SELECT count(*) FROM pipeline_runs",
        "SELECT attempts FROM items WHERE id=1",
    ] {
        assert_eq!(query_scalar::<_, i64>(sql).fetch_one(&db).await.unwrap(), 1);
    }
    assert_eq!(
        query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE status='active'")
            .fetch_one(&db)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn disabled_pipeline_and_paused_classes_do_not_consume_a_night() {
    let app = TestApp::timed().await;
    let disabled = Studio::new(
        app.db.clone(),
        LocalStorage::new(app.dir.path()).unwrap(),
        app.dir.path().join("criteria.md"),
    );
    assert!(disabled.start_scheduler().await.unwrap().is_none());
    disabled.run_due(clock("2030-01-01 21:15")).await.unwrap();
    let response = disabled
        .router()
        .oneshot(
            Request::post("/api/classes/1/run-next")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 409);
    app.request("PATCH", "/api/classes/1", json!({"status":"paused"}), 200)
        .await;
    app.night("2030-01-01 21:15").await;
    assert_eq!(app.total().await, 0);
    assert_eq!(
        query_scalar::<_, i64>("SELECT count(*) FROM jobs")
            .fetch_one(&app.db)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn stage_timeout_is_read_from_toml_and_logged_twice() {
    let app = TestApp::timed().await;
    let root = app.pipeline_copy();
    let file = root.join("context/stage.toml");
    fs::write(
        &file,
        fs::read_to_string(&file)
            .unwrap()
            .replace("timeoutSec = 120", "timeoutSec = 1"),
    )
    .unwrap();
    let studio = app
        .studio
        .clone()
        .with_stub_pipeline(root, Duration::from_secs(2));
    studio.run_due(clock("2030-01-01 21:15")).await.unwrap();
    let item = app.get("/api/items/1").await;
    assert_eq!(item["status"], "failed");
    let jobs = item["stages"].as_array().unwrap();
    assert_eq!(jobs.len(), 2);
    for job in jobs {
        assert_eq!(job["status"], "failed");
        let record = fs::read(app.dir.path().join(job["logKey"].as_str().unwrap())).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&record).unwrap()["error"],
            "Stage timed out"
        );
    }
}
