use school_core::domain::{BookStructure, CurriculumPlan, ItemKind, ItemStatus, Job, JobStatus};
use serde_json::{from_value, json, to_value};

#[test]
fn nested_curriculum_round_trips_with_book_references_and_statuses() {
    let value = json!({
        "id": 1, "classId": 2, "version": 1, "status": "draft",
        "createdAt": "2026-12-18 00:00:00", "approvedAt": null, "skippedRanges": [],
        "chapters": [{
            "id": 3, "order": 1, "title": "Chapter",
            "parts": [{
                "id": 4, "order": 1, "title": "Part",
                "items": [{
                    "id": 5, "order": 1, "kind": "practice", "title": "Item", "goal": "Goal",
                    "bookRefs": [{"bookId": 6, "pageStart": 2, "pageEnd": 3, "headingPath": ["Chapter", "Part"]}],
                    "status": "in_review", "scheduledFor": null, "startedAt": null, "finishedAt": null,
                    "currentVersionId": 1, "attempts": 2, "criteriaVersion": 1, "outputs": [], "error": "Review required"
                }]
            }]
        }]
    });
    let plan: CurriculumPlan = from_value(value.clone()).unwrap();
    let item = &plan.chapters[0].parts[0].items[0];
    assert_eq!(item.kind, ItemKind::Practice);
    assert_eq!(item.status, ItemStatus::InReview);
    assert_eq!(item.book_refs[0].page_end, 3);
    assert_eq!(to_value(plan).unwrap(), value);
}

#[test]
fn outline_is_an_array_of_recursive_headings() {
    let value = json!([{
        "level": 1, "title": "Chapter", "pageStart": 1, "pageEnd": 3,
        "children": [{"level": 2, "title": "Part", "pageStart": 2, "pageEnd": 3, "children": []}]
    }]);
    let outline: BookStructure = from_value(value.clone()).unwrap();
    assert_eq!(outline.0[0].children[0].page_start, 2);
    assert_eq!(to_value(outline).unwrap(), value);
}

#[test]
fn job_progress_uses_flat_fields() {
    let value = json!({
        "id": 1, "itemId": 3, "stage": "context", "percent": 25, "status": "active",
        "logKey": null, "startedAt": null, "finishedAt": null
    });
    let job: Job = from_value(value.clone()).unwrap();
    assert_eq!(job.progress.status, JobStatus::Active);
    assert_eq!(to_value(job).unwrap(), value);
}
