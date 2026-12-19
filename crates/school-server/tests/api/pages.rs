use super::*;
use sqlx::query_scalar;
use std::os::unix::fs::PermissionsExt;

// This fixture follows the production file and CLI contracts, but cannot
// contact a model. Staging real files exercises storage-key translation.
async fn pages_app() -> TestApp {
    let mut app = TestApp::new().await;
    app.ready().await;
    let root = app.dir.path();
    let pipeline = app.pipeline_copy();
    let key: String = query_scalar("SELECT storage_key FROM books WHERE id=1")
        .fetch_one(&app.db)
        .await
        .unwrap();
    let texts = root.join(key.trim_end_matches(".pdf")).join("pages");
    let images = root.join("books/1/images");
    fs::create_dir_all(&texts).unwrap();
    fs::create_dir_all(&images).unwrap();
    for i in 1..=3 {
        fs::write(texts.join(format!("{i:04}.txt")), format!("page {i}")).unwrap();
        fs::write(images.join(format!("{i:04}.png")), format!("image {i}")).unwrap();
    }
    let agents = root.join(".claude/agents");
    fs::create_dir_all(&agents).unwrap();
    for name in [
        "lesson-page-writer",
        "practice-writer",
        "review-writer",
        "page-check",
    ] {
        fs::write(pipeline.join(name).join("prompt.md"), name).unwrap();
        let agent = if name == "page-check" {
            "criteria-reviewer"
        } else {
            name
        };
        fs::write(agents.join(format!("{agent}.md")), agent).unwrap();
    }
    let engine = root.join("engines/pages");
    fs::create_dir_all(&engine).unwrap();
    for file in ["page.css", "page.js", "labels.json"] {
        fs::write(engine.join(file), "{}").unwrap();
    }
    fs::write(engine.join("page.html.j2"),r#"<html dir="rtl"><p id="{{page.blocks[0].id}}">{{page.blocks[0].text|rich}}</p>{{meta.page_id}}</html>"#).unwrap();
    let cli = root.join("agent");
    fs::write(&cli,r#"#!/bin/sh
set -eu
test "$1 $2" = "-p --agent"
test "$4" = "--max-turns"
for task do :; done
dir=$(printf '%s' "$task" | sed -n 's|.*and .*\(data/work/page-[^/]*\)/context.json.*|\1|p')
test -s "$dir/context.json"
grep -q 'page 3' "$dir/context.json"
grep -q 'image 3' "$dir/books/1/images/0003.png"
echo 'diagnostic' >&2
case "$3" in
lesson-page-writer) file=lesson; kind=lesson;;
practice-writer) file=practice; kind=practice; grep -q 'corrected' "$dir/context.json";;
review-writer) file=review; kind=chapter_review; grep -q 'practice' "$dir/context.json";;
criteria-reviewer)
  pass=true
  if ! test -f first-check; then
    touch first-check
    pass=false
  elif test -f fail-check; then
    exit 1
  elif test -f reject-check; then
    pass=false
  fi
  echo "{\"pass\":$pass,\"blocks\":[],\"bookIssues\":[],\"rules\":["
  for id in C1 C2 C3 C4 G1 G2 G3 G4 G5; do echo "{\"id\":\"$id\",\"pass\":true,\"note\":\"ok\"},";done
  echo "{\"id\":\"G6\",\"pass\":$pass,\"note\":\"fix tone\"}]}"
  exit 0;;
*) exit 1;;
esac
text=initial
if test -s "$dir/corrections.json"; then
    grep -q 'fix tone' "$dir/corrections.json"
    grep -q 'initial' "$dir/draft.json"
    text=revised
fi
if test -s "$dir/notes.json"; then
    grep -q 'intro' "$dir/notes.json"
    grep -q 'revised' "$dir/previous.json"
    text=corrected
fi
echo "{\"kind\":\"$kind\",\"title\":\"Test\",\"language\":\"ar\",\"blocks\":[{\"type\":\"paragraph\",\"id\":\"intro\",\"text\":\"**$text**\"}]}" > "$dir/$file.page.json"
echo 'writer output'
"#).unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    app.studio = app.studio.clone().with_page_pipeline(root.into(), cli);
    app.api = app.studio.clone().router();
    app
}

#[tokio::test]
async fn review_all_page_kinds_and_fix_a_section_in_a_new_version() {
    let app = pages_app().await;
    let root = app.dir.path();
    for (id, name) in [(1, "lesson"), (2, "practice"), (3, "review")] {
        let item = app.post("/api/classes/1/run-next").await;
        assert_eq!(item["status"], "in_review");
        let path = format!("/api/items/{id}");
        let data = app.get(&path).await;
        let v = &data["currentVersion"];
        let output = |v: &Value| {
            root.join(
                v["outputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find_map(|s| s.as_str().filter(|s| s.ends_with(&format!("{name}.html"))))
                    .unwrap(),
            )
        };
        let html = fs::read_to_string(output(v)).unwrap();
        assert_eq!(v["qa"]["passed"], true);
        if id == 1 {
            assert!(html.contains("<strong>revised</strong>"));
            assert!(
                v["outputs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|f| f.as_str().unwrap().ends_with("video.mp4"))
            );
            let job = data["stages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|j| j["stage"] == "lesson-page-writer")
                .unwrap();
            let record: Value = serde_json::from_slice(
                &fs::read(root.join(job["logKey"].as_str().unwrap())).unwrap(),
            )
            .unwrap();
            assert_eq!(record["stdout"], "writer output\n");
            assert_eq!(record["stderr"], "diagnostic\n");
            app.request(
                "POST",
                &format!("{path}/request-changes"),
                json!({"versionId":v["id"],"notes":[{"text":"fix","section":"intro"}]}),
                200,
            )
            .await;
            app.post(&format!("{path}/regenerate-now")).await;
            let v2 = app.get(&path).await;
            let updated = fs::read_to_string(output(&v2["currentVersion"])).unwrap();
            assert!(updated.contains("corrected") && updated.contains("item-1-v2"));
            assert_eq!(html, fs::read_to_string(output(v)).unwrap());
        } else {
            assert_eq!(v["qa"]["warnings"], json!([]));
            let context: Value = serde_json::from_slice(
                &fs::read(output(v).with_file_name("context.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(context["previousItems"].as_array().unwrap().len(), id - 1);
            assert_eq!(context["approved"].as_array().unwrap().len(), id - 1);
            assert_eq!(context["pages"].as_array().unwrap().len(), 3);
        }
        app.post(&format!("{path}/approve")).await;
    }
}

#[tokio::test]
async fn undelivered_writer_stays_stubbed_even_with_a_template() {
    let app = pages_app().await;
    fs::remove_file(app.dir.path().join("pipeline/lesson-page-writer/prompt.md")).unwrap();
    app.post("/api/classes/1/run-next").await;
    let data = app.get("/api/items/1").await;
    assert!(
        data["currentVersion"]["qa"]["warnings"][0]
            .as_str()
            .unwrap()
            .contains("Stub outputs only")
    );
}

#[tokio::test]
async fn resume_an_interrupted_second_check_without_a_second_rewrite() {
    let app = pages_app().await;
    let marker = app.dir.path().join("fail-check");
    fs::write(&marker, "").unwrap();
    let run = "/api/classes/1/run-next";
    let response = app
        .send(Request::post(run).body(Body::empty()).unwrap())
        .await;
    assert_eq!(response.status(), 500);
    fs::rename(marker, app.dir.path().join("reject-check")).unwrap();
    let item = app.post(run).await;
    assert_eq!(item["status"], "in_review");
    let data = app.get("/api/items/1").await;
    assert_eq!(data["currentVersion"]["qa"]["passed"], false);
    assert_eq!(data["currentVersion"]["qa"]["warnings"][0], "G6: fix tone");
    let jobs = data["stages"].as_array().unwrap();
    assert_eq!(
        jobs.iter()
            .filter(|j| j["stage"] == "lesson-page-writer")
            .count(),
        2
    );
    assert_eq!(
        jobs.iter().filter(|j| j["stage"] == "page-check").count(),
        4
    );
}
