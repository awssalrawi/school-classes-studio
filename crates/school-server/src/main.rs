use std::{env, io, path::Path};

use school_core::{db, storage::LocalStorage};
use school_server::Studio;
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};

const WEB_ROOT: &str = "apps/web/dist";

fn main() -> io::Result<()> {
    // Read local settings before starting any worker threads. Environment overrides win.
    if Path::new(".env.local").try_exists()? {
        dotenvy::from_path(".env.local").map_err(|_| {
            io::Error::other("Could not load .env.local. Check its format and permissions.")
        })?;
    }
    let port = env::var("SERVER_PORT").unwrap_or_else(|_| "4600".into());
    let port = port
        .parse::<u16>()
        .map_err(|_| io::Error::other("SERVER_PORT must be a valid port number"))?;
    if !Path::new(WEB_ROOT).join("index.html").is_file() {
        return Err(io::Error::other("Missing web build. Run pnpm build first."));
    }
    serve(port)
}

#[tokio::main]
async fn serve(port: u16) -> io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    // Prevent a second server on another port from treating live work as
    // a crash. The OS releases this lock even when the process is killed.
    std::fs::create_dir_all("data/work")?;
    let lock = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open("data/work/server.lock")?;
    lock.try_lock()
        .map_err(|e| io::Error::other(format!("Cannot claim the Studio server lock: {e}")))?;
    let pool = db::open("data/school.db").await.map_err(io::Error::other)?;
    let mut studio = Studio::new(pool, LocalStorage::from_env()?, "docs/VIDEO_CRITERIA.md");
    match env::var("PIPELINE_MODE").unwrap_or_default().as_str() {
        "video" => studio = studio.with_video_pipeline(env::current_dir()?, "claude".into()),
        "pages" => {
            studio = studio.with_page_pipeline(env::current_dir()?, "claude".into());
        }
        "stub" => {
            studio = studio.with_stub_pipeline("pipeline".into(), std::time::Duration::from_secs(2))
        }
        "" => println!("Item generation disabled. Set PIPELINE_MODE=stub for placeholder runs."),
        _ => {
            return Err(io::Error::other(
                "Unsupported PIPELINE_MODE. Use video, pages, stub or leave it unset.",
            ));
        }
    }
    let _scheduler = studio.start_scheduler().await.map_err(io::Error::other)?;
    studio.start_ingest(env::current_dir()?, "claude".into());
    let mut app = studio.router();
    for path in [
        "/school",
        "/review",
        "/criteria",
        "/settings",
        "/classes/{id}",
        "/items/{id}",
    ] {
        app = app.route_service(path, ServeFile::new(Path::new(WEB_ROOT).join("index.html")));
    }
    let app = app.fallback_service(ServeDir::new(WEB_ROOT));
    println!(
        "School Classes Studio is listening at http://{}",
        listener.local_addr()?
    );
    axum::serve(listener, app).await
}
