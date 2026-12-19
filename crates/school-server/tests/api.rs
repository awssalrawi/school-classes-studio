use std::{fs, time::Duration};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use http_body_util::BodyExt;
use lopdf::{Document, Object, dictionary};
use school_core::{db, storage::LocalStorage};
use school_server::Studio;
use serde_json::{Value, json};
use tower::ServiceExt;

struct TestApp {
    studio: Studio,
    api: Router,
    db: sqlx::SqlitePool,
    dir: tempfile::TempDir,
}

impl TestApp {
    async fn new() -> Self {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let work = root.join("data/work");
        fs::create_dir_all(&work).unwrap();
        let dir = tempfile::tempdir_in(work).unwrap();
        let db = db::open(dir.path().join("school.db")).await.unwrap();
        let storage = LocalStorage::new(dir.path()).unwrap();
        let criteria = dir.path().join("criteria.md");
        fs::copy(root.join("docs/VIDEO_CRITERIA.md"), &criteria).unwrap();
        let studio = Studio::new(db.clone(), storage, criteria)
            .with_stub_pipeline(root.join("pipeline"), Duration::ZERO);
        let api = studio.clone().router();
        Self {
            studio,
            api,
            db,
            dir,
        }
    }

    async fn send(&self, request: Request<Body>) -> Response {
        self.api.clone().oneshot(request).await.unwrap()
    }

    async fn request(&self, method: &str, uri: &str, data: Value, status: u16) -> Value {
        let mut req = Request::builder().method(method).uri(uri);
        let body = if data.is_null() {
            Body::empty()
        } else {
            req = req.header("Content-Type", "application/json");
            Body::from(data.to_string())
        };
        let res = self.send(req.body(body).unwrap()).await;
        let actual = res.status();
        let bytes = to_bytes(res.into_body(), 1 << 20).await.unwrap();
        assert_eq!(
            actual,
            status,
            "{method} {uri}: {}",
            String::from_utf8_lossy(&bytes)
        );
        if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        }
    }

    async fn get(&self, uri: &str) -> Value {
        self.request("GET", uri, Value::Null, 200).await
    }

    async fn post(&self, uri: &str) -> Value {
        self.request("POST", uri, Value::Null, 200).await
    }

    async fn create(&self) {
        let class = self.request("POST","/api/classes",json!({
            "branchId":6,"subjectNameAr":"مادة","subjectNameEn":"Subject","language":"ar","color":"#2563eb"
        }),201).await;
        assert_eq!(class["status"], "draft");
    }

    async fn upload(&self, pdf: &[u8]) -> Response {
        let mut body = b"--part\r\nContent-Disposition: form-data; name=\"file\"; filename=\"book.pdf\"\r\nContent-Type: application/pdf\r\n\r\n".to_vec();
        body.extend(pdf);
        body.extend(b"\r\n--part--\r\n");
        self.send(
            Request::post("/api/classes/1/books")
                .header("Content-Type", "multipart/form-data; boundary=part")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
    }

    async fn ready(&self) {
        self.create().await;
        assert_eq!(self.upload(&pdf()).await.status(), StatusCode::CREATED);
        let books = self.get("/api/classes/1/books").await;
        assert_eq!(books[0]["pages"], 3);
        assert_eq!(books[0]["ingestStatus"], "queued");
        let plan = self
            .request("PUT", "/api/classes/1/plan", draft(3), 200)
            .await;
        assert_eq!(plan["status"], "draft");
        assert_eq!(
            self.post("/api/classes/1/plan/approve").await["status"],
            "approved"
        );
        assert_eq!(self.get("/api/classes/1").await["status"], "ready");
        assert_eq!(self.post("/api/classes/1/start").await["status"], "running");
    }
}

// A three-page blank PDF with a real page tree and cross-reference table.
fn pdf() -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let kids: Vec<Object> = (0..3)
        .map(|_| {
            doc.add_object(dictionary!{
        "Type"=>"Page","Parent"=>pages,"MediaBox"=>vec![0.into(),0.into(),612.into(),792.into()]
    }).into()
        })
        .collect();
    doc.objects.insert(
        pages,
        dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>3}.into(),
    );
    let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    doc.trailer.set("Root", root);
    let mut out = vec![];
    doc.save_to(&mut out).unwrap();
    out
}

fn draft(last: u32) -> Value {
    let items: Vec<_> = ["video", "practice", "chapter_review"]
        .into_iter()
        .map(|kind| {
            json!({
                "kind":kind,"title":"Test","goal":"Test",
                "bookRefs":[{"bookId":1,"pageStart":1,"pageEnd":last,"headingPath":["Unit"]}]
            })
        })
        .collect();
    json!({"chapters":[{"title":"Unit","parts":[{"title":"Part","items":items}]}]})
}

#[tokio::test]
async fn upload_plan_approve_start_and_schedule() {
    let app = TestApp::new().await;
    app.request(
        "PUT",
        "/api/settings",
        json!({"nightlyAt":"21:15","reviewBacklogLimit":3}),
        200,
    )
    .await;
    app.ready().await;
    let plan = app.get("/api/classes/1/plan").await;
    let items = plan["chapters"][0]["parts"][0]["items"].as_array().unwrap();
    let dates: Vec<_> = items
        .iter()
        .map(|i| {
            chrono::NaiveDateTime::parse_from_str(i["scheduledFor"].as_str().unwrap(), "%F %T")
                .unwrap()
        })
        .collect();
    assert_eq!(dates.len(), 3);
    assert_eq!(dates[0].time().to_string(), "21:15:00");
    assert!(
        dates
            .windows(2)
            .all(|d| d[1] - d[0] == chrono::TimeDelta::days(1))
    );
    assert_eq!(items[2]["kind"], "chapter_review");
    let school = app.get("/api/school").await;
    assert_eq!(
        school["grades"][4]["branches"][0]["classes"][0]["counts"]["queued"],
        3
    );
    app.request("PUT", "/api/classes/1/plan", draft(3), 409)
        .await;
    app.request("DELETE", "/api/classes/1", Value::Null, 409)
        .await;
    app.request(
        "PATCH",
        "/api/classes/1",
        json!({"status":"paused","subjectNameEn":"Updated"}),
        200,
    )
    .await;
    app.request("POST", "/api/classes/1/run-next", Value::Null, 409)
        .await;
    app.request("PATCH", "/api/classes/1", json!({"status":"running"}), 200)
        .await;
    assert_eq!(app.get("/api/classes/1").await["subjectNameEn"], "Updated");
}

#[tokio::test]
async fn progress_and_review_ready_are_delivered_on_the_open_event_stream() {
    let app = TestApp::new().await;
    app.ready().await;
    let response = app
        .send(Request::get("/api/events").body(Body::empty()).unwrap())
        .await;
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let mut stream = response.into_body();
    app.post("/api/classes/1/run-next").await;
    let mut stages = vec![];
    let mut midpoints = vec![];
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(2), stream.frame())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .into_data()
            .unwrap();
        let text = std::str::from_utf8(&frame).unwrap();
        let message: Value =
            serde_json::from_str(text.strip_prefix("data: ").unwrap().trim()).unwrap();
        assert_eq!(message["classId"], 1);
        assert_eq!(message["itemId"], 1);
        if message["type"] == "review_ready" {
            assert_eq!(message["status"], "in_review");
            break;
        }
        assert_eq!(message["type"], "progress");
        let stage = message["stage"].as_str().unwrap().to_owned();
        if message["status"] == "active" && message["percent"] == 50 {
            midpoints.push(stage);
        } else if message["status"] == "active" {
            assert_eq!(message["percent"], 0);
            stages.push(stage);
        } else {
            assert_eq!(message["percent"], 100);
            assert_eq!(stages.last(), Some(&stage));
        }
    }
    assert_eq!(midpoints, stages);
    assert_eq!(stages.first().unwrap(), "context");
    assert!(stages.iter().any(|s| s == "qa"));
    assert_eq!(stages.last().unwrap(), "publish");
    assert_eq!(
        app.get("/api/activity").await["events"][0]["type"],
        "review_ready"
    );
}

#[tokio::test]
async fn pinned_notes_revision_approval_and_version_history() {
    let app = TestApp::new().await;
    app.ready().await;
    let first = app.post("/api/classes/1/run-next").await;
    assert_eq!(first["status"], "in_review");
    assert_eq!(first["outputs"], json!([]));
    let inbox = app.get("/api/reviews/inbox").await;
    assert_eq!(inbox[0]["version"]["version"], 1);
    assert_eq!(inbox[0]["class"]["id"], 1);
    assert!(!inbox[0]["qaWarnings"].as_array().unwrap().is_empty());
    app.request(
        "POST",
        "/api/items/1/request-changes",
        json!({"notes":[{"text":"x","atSec":-1}]}),
        400,
    )
    .await;
    let change = app.request("POST","/api/items/1/request-changes",json!({
        "versionId":first["currentVersionId"],
        "notes":[{"text":"Timing","atSec":12.5,"applyToAll":true},{"text":"Page note","section":"overview"}]
    }),200).await;
    assert_eq!(change["status"], "changes_requested");
    app.request("POST", "/api/items/1/approve", Value::Null, 409)
        .await;
    assert_eq!(
        app.get("/api/items/1").await["stages"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["stage"],
        "feedback-triage"
    );
    let second = app.post("/api/items/1/regenerate-now").await;
    assert_eq!(second["status"], "in_review");
    assert_ne!(first["currentVersionId"], second["currentVersionId"]);
    app.request(
        "POST",
        "/api/items/1/approve",
        json!({"versionId":first["currentVersionId"]}),
        409,
    )
    .await;
    let done = app.post("/api/items/1/approve").await;
    assert_eq!(done["status"], "done");
    assert_eq!(app.get("/api/reviews/inbox").await, json!([]));
    let versions = app.get("/api/items/1/versions").await;
    assert_eq!(versions.as_array().unwrap().len(), 2);
    assert_eq!(versions[0]["reviews"][0]["notes"][0]["atSec"], 12.5);
    assert_eq!(versions[0]["reviews"][0]["notes"][1]["section"], "overview");
    assert_eq!(versions[1]["reason"], "revision");
    assert_eq!(versions[1]["reviews"][0]["decision"], "approve");
    assert_eq!(done["outputs"], versions[1]["outputs"]);
    for v in versions.as_array().unwrap() {
        let receipt = app.get(v["outputUrls"][0].as_str().unwrap()).await;
        assert_eq!(receipt["version"], v["version"]);
    }
    app.request("POST", "/api/items/1/approve", Value::Null, 409)
        .await;
}

#[tokio::test]
async fn coverage_blocks_gaps_and_tracks_skips_without_double_counting() {
    let app = TestApp::new().await;
    app.create().await;
    assert_eq!(app.upload(b"not a PDF").await.status(), 400);
    assert_eq!(app.upload(&pdf()).await.status(), 201);
    assert_eq!(app.upload(&pdf()).await.status(), 201);
    app.request("PUT", "/api/classes/1/plan", draft(4), 400)
        .await;
    app.request("PUT", "/api/classes/1/plan", draft(2), 200)
        .await;
    let report = app.get("/api/classes/1/coverage").await;
    assert_eq!(report["coverage"][0]["itemIds"], json!([1, 2, 3]));
    assert_eq!(
        report["uncovered"],
        json!([
        {"bookId":1,"pageStart":3,"pageEnd":3},{"bookId":2,"pageStart":1,"pageEnd":3}])
    );
    app.request("POST", "/api/classes/1/plan/approve", Value::Null, 409)
        .await;
    app.request("POST", "/api/classes/1/start", Value::Null, 409)
        .await;
    let mut updated = draft(2);
    updated["skippedRanges"] = report["uncovered"].clone();
    let plan = app
        .request("PUT", "/api/classes/1/plan", updated, 200)
        .await;
    assert_eq!(plan["version"], 2);
    assert_eq!(plan["skippedRanges"], report["uncovered"]);
    let saved = app.get("/api/classes/1/plan").await;
    app.request("PUT", "/api/classes/1/plan", saved, 200).await;
    assert_eq!(app.get("/api/classes/1/coverage").await["complete"], true);
    app.post("/api/classes/1/plan/approve").await;
    let school = app.get("/api/school").await;
    assert_eq!(
        school["grades"][4]["branches"][0]["classes"][0]["counts"]["queued"],
        3
    );
}

#[tokio::test]
async fn proposals_change_only_the_test_document_on_acceptance() {
    let app = TestApp::new().await;
    app.ready().await;
    app.post("/api/classes/1/run-next").await;
    let previous = app.get("/api/criteria").await;
    assert_eq!(app.get("/api/settings").await["reviewBacklogLimit"], 5);
    app.request(
        "POST",
        "/api/items/1/request-changes",
        json!({"notes":[
            {"text":"Timing","applyToAll":true},{"text":"Other","applyToAll":true},{"text":"Local"}
        ]}),
        200,
    )
    .await;
    assert_eq!(
        app.get("/api/criteria/proposals")
            .await
            .as_array()
            .unwrap()
            .len(),
        2
    );
    app.request(
        "POST",
        "/api/criteria/proposals/2",
        json!({"decision":"reject"}),
        200,
    )
    .await;
    assert_eq!(previous, app.get("/api/criteria").await);
    let rule = app
        .request(
            "POST",
            "/api/criteria/proposals/1",
            json!({"decision":"accept","editedText":"Updated rule <script>"}),
            200,
        )
        .await;
    assert_eq!(rule["status"], "accepted");
    assert!(rule["ruleId"].is_string());
    let updated = app.get("/api/criteria").await;
    assert_eq!(
        updated["version"],
        previous["version"].as_u64().unwrap() + 1
    );
    assert!(updated["feedbackLog"].as_str().unwrap().contains("Timing"));
    let html = updated["html"].as_str().unwrap();
    assert!(html.contains("Updated rule"));
    assert!(!html.contains("<script>"));
    assert_eq!(app.get("/api/criteria/proposals").await, json!([]));
    app.request(
        "POST",
        "/api/criteria/proposals/1",
        json!({"decision":"accept"}),
        409,
    )
    .await;
    app.post("/api/items/1/regenerate-now").await;
    assert_eq!(
        app.get("/api/items/1").await["criteriaVersion"],
        updated["version"]
    );
}

#[tokio::test]
async fn retry_precedes_the_queue_and_only_one_review_wins() {
    let app = TestApp::new().await;
    app.ready().await;
    app.request("POST", "/api/items/1/retry", Value::Null, 409)
        .await;
    sqlx::query("UPDATE items SET status='failed',error='test' WHERE id=3")
        .execute(&app.db)
        .await
        .unwrap();
    assert_eq!(app.post("/api/items/3/retry").await["status"], "queued");
    assert_eq!(app.post("/api/classes/1/run-next").await["id"], 3);
    assert_eq!(app.get("/api/items/3/versions").await[0]["reason"], "retry");
    let approve = || {
        app.send(
            Request::post("/api/items/3/approve")
                .body(Body::empty())
                .unwrap(),
        )
    };
    let (a, b) = tokio::join!(approve(), approve());
    let mut codes = [a.status().as_u16(), b.status().as_u16()];
    codes.sort_unstable();
    assert_eq!(codes, [200, 409]);
    assert_eq!(
        app.get("/api/items/3/versions").await[0]["reviews"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    app.request("PATCH", "/api/classes/1", json!({"status":"paused"}), 200)
        .await;
    app.request("DELETE", "/api/classes/1", Value::Null, 204)
        .await;
    app.request("GET", "/api/items/3", Value::Null, 404).await;
}

#[tokio::test]
async fn media_handles_ranges_and_refuses_private_paths() {
    let app = TestApp::new().await;
    let output = app.dir.path().join("outputs");
    fs::create_dir(&output).unwrap();
    fs::write(output.join("sample.mp4"), b"0123456789").unwrap();
    let range = |spec| {
        app.send(
            Request::get("/media/outputs/sample.mp4")
                .header("Range", spec)
                .body(Body::empty())
                .unwrap(),
        )
    };
    let partial = range("bytes=2-5").await;
    assert_eq!(partial.status(), 206);
    assert_eq!(partial.headers()["content-range"], "bytes 2-5/10");
    assert_eq!(partial.headers()["content-type"], "video/mp4");
    assert_eq!(
        &to_bytes(partial.into_body(), 10).await.unwrap()[..],
        b"2345"
    );
    assert_eq!(range("bytes=12-").await.status(), 416);
    for uri in [
        "/media/school.db",
        "/media/work/file",
        "/media/outputs/%2e%2e/school.db",
        "/media/outputs",
    ] {
        assert_eq!(
            app.send(Request::get(uri).body(Body::empty()).unwrap())
                .await
                .status(),
            404
        );
    }
}

#[tokio::test]
async fn settings_reject_bad_times_and_read_only_fields_without_partial_writes() {
    let app = TestApp::new().await;
    let before = app.get("/api/settings").await;
    assert!(before["providers"]["elevenLabs"].is_boolean());
    assert_eq!(before["aiVideoEnabled"], false);
    for flag in [true, false] {
        app.request("PUT", "/api/settings", json!({"aiVideoEnabled":flag}), 200)
            .await;
        assert_eq!(app.get("/api/settings").await["aiVideoEnabled"], flag);
    }
    app.request("PUT", "/api/settings", json!({"nightlyAt":"25:00"}), 400)
        .await;
    app.request(
        "PUT",
        "/api/settings",
        json!({"nightlyAt":"19:01","reviewBacklogLimit":0}),
        400,
    )
    .await;
    app.request("PUT", "/api/settings", json!({"storageBackend":"s3"}), 422)
        .await;
    assert_eq!(app.get("/api/settings").await, before);
}

const ARABIC: &[u8] = include_bytes!("../../school-core/tests/fixtures/arabic.pdf");
const ENGLISH: &[u8] = include_bytes!("../../school-core/tests/fixtures/english.pdf");

impl TestApp {
    async fn ingest(&self, executable: std::path::PathBuf, seconds: u64) -> String {
        let mut events = self
            .send(Request::get("/api/events").body(Body::empty()).unwrap())
            .await
            .into_body();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let worker = self.studio.start_ingest(root, executable);
        let event = tokio::time::timeout(Duration::from_secs(seconds), async {
            loop {
                let bytes = events.frame().await.unwrap().unwrap().into_data().unwrap();
                let text = std::str::from_utf8(&bytes).unwrap();
                let Some(data) = text.strip_prefix("data: ") else {
                    continue;
                };
                let event: Value = serde_json::from_str(data.trim()).unwrap();
                assert_eq!(event["classId"], 1);
                if event["type"] != "progress" {
                    break event["type"].as_str().unwrap().to_owned();
                }
            }
        })
        .await
        .unwrap();
        worker.abort();
        event
    }
}

#[tokio::test]
#[ignore = "uses signed-in Claude Code with the two synthetic PDFs"]
async fn live_planner() {
    for (language, pdf) in [("ar", ARABIC), ("en", ENGLISH)] {
        let app = TestApp::new().await;
        app.request("POST","/api/classes",json!({
            "branchId":1,"subjectNameAr":"القراءة","subjectNameEn":"Reading","language":language,"color":"#2563eb"
        }),201).await;
        assert_eq!(app.upload(pdf).await.status(), 201);
        assert_eq!(app.ingest("claude".into(), 1850).await, "plan_ready");
        let draft = app.get("/api/classes/1/plan").await;
        assert_eq!(draft["status"], "draft");
        assert_eq!(draft["chapters"].as_array().unwrap().len(), 2);
        assert_eq!(app.get("/api/classes/1/coverage").await["complete"], true);
        println!("Verified {language} draft and coverage");
    }
}

// A deterministic CLI double for CI. It checks the actual arguments and
// staged inputs and records attempts outside the disposable planner folder.
#[cfg(unix)]
fn planner_double(app: &TestApp, invalid: bool) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = app.dir.path().join("planner");
    let mut plan = draft(3);
    let chapter = &mut plan["chapters"][0];
    chapter["id"] = 1.into();
    chapter["order"] = 0.into();
    let part = &mut chapter["parts"][0];
    part["id"] = 1.into();
    part["order"] = 0.into();
    for (i, item) in part["items"].as_array_mut().unwrap().iter_mut().enumerate() {
        item["id"] = (i + 1).into();
        item["order"] = i.into();
        item["status"] = "queued".into();
        item["outputs"] = json!([]);
        item["attempts"] = 0.into();
        item["bookRefs"][0]["pageStart"] = 2.into();
    }
    let plan = json!({"id":0,"classId":1,"version":1,"status":"draft","createdAt":"2026-12-18T12:00:00Z",
        "chapters":plan["chapters"], "skippedRanges":[{"bookId":1,"pageStart":1,"pageEnd":1}]});
    let coverage = json!([
        {"planId":0,"bookId":1,"pageStart":1,"pageEnd":1,"headingPath":["Cover"],"itemIds":[],"skipped":true},
        {"planId":0,"bookId":1,"pageStart":2,"pageEnd":2,"headingPath":["First"],"itemIds":[1,3],"skipped":false},
        {"planId":0,"bookId":1,"pageStart":3,"pageEnd":3,"headingPath":["Second"],"itemIds":[2,if invalid {999} else {3}],"skipped":false}
    ]);
    let script = format!(
        r#"#!/bin/sh
set -eu
test "$1 $2 $3" = "-p --agent curriculum-planner"
for prompt do :; done
dir=$(printf '%s\n' "$prompt" | sed -n '1s|.*Read \(data/work/ingest-[^/]*\)/class.json.*|\1|p')
test -n "$dir"
grep -q '"classId": 1' "$dir/class.json"
test -s "$dir/books/1/book-structure.json"
test -s "$dir/books/1/pages/0003.txt"
test -s "$dir/books/1/images/0001.png"
test -s "$dir/books/1/images/0003.png"
test ! -e "$dir/books/1/toc.txt"
printf '%s' "$prompt" | grep -q 'toc.txt'
printf '%s' "$prompt" | grep -q 'images/NNNN.png'
attempts="$(dirname "$0")/attempts"
echo attempt >> "$attempts"
if [ "$(wc -l < "$attempts")" -eq 1 ]; then
    echo '{{' > "$dir/plan.json"
    exit 0
fi
printf '%s' "$prompt" | grep -q 'Validation error: Invalid JSON in plan.json'
test ! -e "$dir/plan.json"
echo '{plan}' > "$dir/plan.json"
echo '{coverage}' > "$dir/coverage.json"
"#
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[cfg(unix)]
#[tokio::test]
async fn upload_to_plan_ready_retries_and_remaps_split_coverage() {
    for (pdf, text) in [
        (ARABIC, "قرأت مريم الكتاب مع سامي."),
        (ENGLISH, "Maya opened the book and read with Sami."),
    ] {
        let app = TestApp::new().await;
        app.create().await;
        assert_eq!(app.upload(pdf).await.status(), 201);
        // A reused SQLite ID can have stale files from a longer book.
        let previous = app.dir.path().join("books/1");
        fs::create_dir_all(previous.join("images")).unwrap();
        fs::write(previous.join("images/0004.png"), b"old").unwrap();
        fs::write(previous.join("toc.txt"), b"old").unwrap();
        // Make the permanent item IDs different from the temporary IDs.
        app.request("PUT", "/api/classes/1/plan", draft(3), 200)
            .await;
        assert_eq!(
            app.ingest(planner_double(&app, false), 20).await,
            "plan_ready"
        );
        let draft = app.get("/api/classes/1/plan").await;
        assert_eq!(draft["status"], "draft");
        assert_eq!(draft["version"], 2);
        assert_eq!(draft["skippedRanges"][0]["pageEnd"], 1);
        let items = &draft["chapters"][0]["parts"][0]["items"];
        assert_eq!(items[0]["id"], 4);
        let report = app.get("/api/classes/1/coverage").await;
        assert_eq!(report["complete"], true);
        let rows = &report["coverage"];
        assert_eq!(rows[0]["headingPath"], json!(["Cover"]));
        assert_eq!(rows[1]["planId"], draft["id"]);
        assert_eq!(rows[1]["itemIds"], json!([4, 6]));
        assert_eq!(rows[2]["itemIds"], json!([5, 6]));
        assert_eq!(rows[2]["headingPath"], json!(["Second"]));
        let book = &app.get("/api/classes/1/books").await[0];
        assert_eq!(book["ingestStatus"], "done");
        let dir = app
            .dir
            .path()
            .join(book["storageKey"].as_str().unwrap())
            .with_extension("");
        assert!(
            fs::read_to_string(dir.join("pages/0002.txt"))
                .unwrap()
                .contains(text)
        );
        let structure: Value =
            serde_json::from_slice(&fs::read(dir.join("book-structure.json")).unwrap()).unwrap();
        assert_eq!(structure, book["structure"]);
        let images = app.dir.path().join("books/1/images");
        assert_eq!(fs::read_dir(&images).unwrap().count(), 3);
        assert!(!previous.join("toc.txt").exists());
        for n in 1..=3 {
            let png = fs::read(images.join(format!("{n:04}.png"))).unwrap();
            assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
            assert!(png.ends_with(b"IEND\xaeB\x60\x82"));
        }
        assert_eq!(structure.as_array().unwrap().len(), 2);
        assert_eq!(
            fs::read_to_string(app.dir.path().join("attempts"))
                .unwrap()
                .lines()
                .count(),
            2
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn invalid_retry_leaves_no_draft_or_coverage() {
    let app = TestApp::new().await;
    app.create().await;
    assert_eq!(app.upload(ENGLISH).await.status(), 201);
    assert_eq!(
        app.ingest(planner_double(&app, true), 20).await,
        "ingest_failed"
    );
    app.request("GET", "/api/classes/1/plan", Value::Null, 404)
        .await;
    assert_eq!(
        app.get("/api/classes/1/books").await[0]["ingestStatus"],
        "failed"
    );
    assert_eq!(
        fs::read_to_string(app.dir.path().join("attempts"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM coverage")
        .fetch_one(&app.db)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[cfg(unix)]
#[tokio::test]
async fn interrupted_job_recovers_and_a_failed_coverage_insert_rolls_back_the_tree() {
    let app = TestApp::new().await;
    app.create().await;
    assert_eq!(app.upload(ENGLISH).await.status(), 201);
    sqlx::query("UPDATE ingest_jobs SET status='active'")
        .execute(&app.db)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TRIGGER reject_coverage BEFORE INSERT ON coverage
        WHEN new.page_start=3 BEGIN SELECT RAISE(ABORT, 'test failure'); END",
    )
    .execute(&app.db)
    .await
    .unwrap();
    assert_eq!(
        app.ingest(planner_double(&app, false), 20).await,
        "ingest_failed"
    );
    let count:i64=sqlx::query_scalar("SELECT (SELECT count(*) FROM plans)+(SELECT count(*) FROM items)+(SELECT count(*) FROM coverage)").fetch_one(&app.db).await.unwrap();
    assert_eq!(count, 0);
    assert_eq!(
        app.get("/api/classes/1/books").await[0]["ingestStatus"],
        "failed"
    );
    assert!(app.dir.path().join("attempts").is_file());
}

#[cfg(unix)]
#[tokio::test]
async fn empty_pages_fail_before_invoking_the_planner() {
    let app = TestApp::new().await;
    app.create().await;
    assert_eq!(app.upload(&pdf()).await.status(), 201);
    assert_eq!(
        app.ingest(planner_double(&app, false), 20).await,
        "ingest_failed"
    );
    assert!(!app.dir.path().join("attempts").exists());
    app.request("GET", "/api/classes/1/plan", Value::Null, 404)
        .await;
}

#[path = "api/nightly.rs"]
mod nightly;

#[tokio::test]
async fn queued_edits_preserve_coverage_schedule_and_started_items() {
    let app = TestApp::new().await;
    app.ready().await;
    let uri = "/api/classes/1/plan";
    let coverage = app.get("/api/classes/1/coverage").await;
    let plan = app.get(uri).await;
    let mut edits = plan["chapters"][0]["parts"][0]["items"].clone();
    let date = edits[0]["scheduledFor"].clone();
    edits.as_array_mut().unwrap().swap(0, 1);
    edits[0]["title"] = json!("Updated");
    let saved = app.request("PATCH", uri, edits.clone(), 200).await;
    let first = &saved["chapters"][0]["parts"][0]["items"][0];
    assert_eq!(first["scheduledFor"], date);
    assert_eq!(first["title"], "Updated");
    assert_eq!(first["id"], edits[0]["id"]);
    assert_eq!(app.get("/api/classes/1/coverage").await, coverage);
    app.post("/api/classes/1/run-next").await;
    edits[0]["title"] = json!("Too late");
    app.request("PATCH", uri, edits, 409).await;
    assert_eq!(
        app.get(uri).await["chapters"][0]["parts"][0]["items"][0]["title"],
        "Updated"
    );
}

#[cfg(unix)]
#[path = "api/pages.rs"]
mod pages;
