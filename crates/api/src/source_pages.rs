use std::time::Instant;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::Response;
use ingest::render_page_png;
use storage::{source_page_key, source_upload_key, BlobStore, SourceRepository};

use crate::error::ApiError;
use crate::state::AppState;

pub async fn get_page(
    State(state): State<AppState>,
    Path((source_id, page_raw)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    let page = page_raw
        .parse::<u32>()
        .map_err(|_| ApiError::Invalid("page must be a positive integer"))?;
    if page == 0 {
        return Err(ApiError::Invalid("page must be at least 1"));
    }

    let source = state
        .store
        .get_source(&source_id)
        .await?
        .ok_or(ApiError::NotFound)?;

    let page_key = source_page_key(&source_id, page);
    if let Some(cached) = state
        .blob
        .get(&page_key)
        .await
        .map_err(blob_err)?
    {
        return png_response(cached, true);
    }

    if !source.file_name.to_ascii_lowercase().ends_with(".pdf") {
        return Err(ApiError::NotFound);
    }

    let upload_key = source_upload_key(&source_id, &source.file_name);
    let original = state
        .blob
        .get(&upload_key)
        .await
        .map_err(blob_err)?
        .ok_or(ApiError::NotFound)?;

    let started = Instant::now();
    let png = render_page_png(&original, page).map_err(|err| ApiError::InvalidOwned(err.to_string()))?;
    state
        .blob
        .put(&page_key, &png)
        .await
        .map_err(blob_err)?;
    tracing::info!(
        source_id = %source_id,
        page,
        elapsed_ms = started.elapsed().as_millis(),
        bytes = png.len(),
        "rendered source page"
    );
    png_response(png, false)
}

fn png_response(bytes: Vec<u8>, cache_hit: bool) -> Result<Response, ApiError> {
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, "image/png".parse().unwrap());
    headers.insert(
        header::CACHE_CONTROL,
        if cache_hit {
            "private, max-age=86400"
        } else {
            "private, max-age=3600"
        }
        .parse()
        .unwrap(),
    );
    Ok(response)
}

fn blob_err(err: storage::BlobError) -> ApiError {
    ApiError::Upstream(err.to_string())
}