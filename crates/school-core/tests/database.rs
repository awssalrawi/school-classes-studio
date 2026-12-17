use school_core::db;
use sqlx::{SqlitePool, query, query_as, query_scalar};

async fn check_seed(pool: &SqlitePool) {
    let grades: Vec<(i64, String, i64, String, String)> =
        query_as("SELECT id, stage, number, name_en, name_ar FROM grades ORDER BY id")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(grades.len(), 6);
    for (index, (id, stage, number, name_en, name_ar)) in grades.into_iter().enumerate() {
        let label = if index < 3 {
            "Intermediate"
        } else {
            "Preparatory"
        };
        assert_eq!(id, index as i64 + 1);
        assert_eq!(stage, label.to_lowercase());
        assert_eq!(number, index as i64 % 3 + 1);
        assert_eq!(name_en, format!("{label} {number}"));
        assert!(!name_ar.is_empty());
    }
    let branches: Vec<(i64, String)> =
        query_as("SELECT grade_id, kind FROM branches ORDER BY grade_id, kind")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(branches.len(), 9);
    for id in 1..=6 {
        let actual: Vec<_> = branches
            .iter()
            .filter(|(grade, _)| *grade == id)
            .map(|(_, kind)| kind.as_str())
            .collect();
        if id <= 3 {
            assert_eq!(actual, ["general"]);
        } else {
            assert_eq!(actual, ["literary", "scientific"]);
        }
    }
}

#[tokio::test]
async fn fresh_database_can_be_reopened_without_reseeding() {
    let dir = common::scratch();
    let path = dir.path().join("nested/school.db");
    let pool = db::open(&path).await.unwrap();
    check_seed(&pool).await;
    query("INSERT INTO settings VALUES ('example', 'preserved')")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let pool = db::open(&path).await.unwrap();
    check_seed(&pool).await;
    let value: String = query_scalar("SELECT value FROM settings WHERE key = 'example'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(value, "preserved");
    pool.close().await;
}

#[tokio::test]
async fn item_constraints_apply_across_plans_and_allow_different_classes() {
    let dir = common::scratch();
    let pool = db::open(dir.path().join("school.db")).await.unwrap();
    sqlx::raw_sql(
        "
        INSERT INTO classes (id, branch_id, subject_name_ar, subject_name_en, language, color)
            VALUES (1, 6, 'أ', 'A', 'ar', 'blue'), (2, 7, 'ب', 'B', 'ar', 'green');
        INSERT INTO books (class_id, title, storage_key) VALUES (1, 'Test', 'books/1/test.pdf');
        INSERT INTO plans (id, class_id, version) VALUES (1, 1, 1), (2, 1, 2), (3, 2, 1);
        INSERT INTO chapters (id, plan_id, ord, title) SELECT id, id, 1, 'Chapter' FROM plans;
        INSERT INTO parts (id, chapter_id, ord, title) SELECT id, id, 1, 'Part' FROM chapters;
        INSERT INTO items (id, part_id, ord, kind, title, goal, book_refs_json)
            SELECT id, id, 1, 'video', 'Test', 'Test', '[]' FROM parts;
        INSERT INTO jobs (item_id, stage) VALUES (1, 'context');
        INSERT INTO feedback (item_id, text) VALUES (1, 'Test');
        UPDATE items SET status = 'active' WHERE id IN (1, 3);
    ",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(
        query("UPDATE items SET status = 'active' WHERE id = 2")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        query(
            "INSERT INTO items (part_id, ord, kind, title, goal, book_refs_json, status)
           VALUES (2, 2, 'practice', 'Test', 'Test', '[]', 'active')"
        )
        .execute(&pool)
        .await
        .is_err()
    );
    assert!(
        query("UPDATE items SET status = 'unknown'")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        query("UPDATE jobs SET percent = 101")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        query("UPDATE feedback SET item_id = 999")
            .execute(&pool)
            .await
            .is_err()
    );
    query("UPDATE items SET status = 'needs_review' WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    query("UPDATE items SET status = 'active' WHERE id = 2")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
}

mod common;
