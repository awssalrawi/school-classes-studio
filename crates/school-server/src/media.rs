use crate::{Result, Studio, blocking, missing};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

pub async fn serve(
    State(app): State<Studio>,
    Path(key): Path<String>,
    headers: HeaderMap,
) -> Result<Response> {
    if !key.starts_with("outputs/") && !key.starts_with("books/") {
        return Err(missing());
    }
    let mime = mime_guess::from_path(&key).first_or_octet_stream();
    let file = blocking(move || Ok(app.storage.open_file(&key)?)).await?;
    let mut file = tokio::fs::File::from_std(file);
    let size = file.metadata().await?.len();
    let mut length = size;
    let mut response = Response::builder()
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_TYPE, mime.as_ref())
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, "sandbox allow-scripts; default-src 'none'; img-src data:; media-src 'self' data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; font-src data:");
    if let Some(range) = headers.get(header::RANGE) {
        let ranges = range
            .to_str()
            .ok()
            .and_then(|s| http_range_header::parse_range_header(s).ok())
            .and_then(|r| r.validate(size).ok());
        let Some([range]) = ranges.as_deref() else {
            return Ok((
                StatusCode::RANGE_NOT_SATISFIABLE,
                [(header::CONTENT_RANGE, format!("bytes */{size}"))],
            )
                .into_response());
        };
        file.seek(std::io::SeekFrom::Start(*range.start())).await?;
        length = range.end() - range.start() + 1;
        response = response.status(StatusCode::PARTIAL_CONTENT).header(
            header::CONTENT_RANGE,
            format!("bytes {}-{}/{size}", range.start(), range.end()),
        );
    }
    Ok(response
        .header(header::CONTENT_LENGTH, length)
        .body(Body::from_stream(ReaderStream::new(file.take(length))))
        .unwrap())
}
