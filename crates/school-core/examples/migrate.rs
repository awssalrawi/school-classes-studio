//! Initialize the local database from the workspace root.
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), sqlx::Error> {
    let pool = school_core::db::open("data/school.db").await?;
    let (grades, branches): (i64, i64) =
        sqlx::query_as("SELECT (SELECT count(*) FROM grades), (SELECT count(*) FROM branches)")
            .fetch_one(&pool)
            .await?;
    println!("data/school.db contains {grades} grades and {branches} branches.");
    pool.close().await;
    Ok(())
}
