use axum::body::Bytes;
use axum::extract::{multipart::MultipartError, Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use study_core::{NewSource, Source};

use crate::error::ApiError;
use crate::flags;
use crate::idempotency;
use crate::jobs::{spawn_ingest, spawn_reembed, spawn_resume};
use crate::page::PageQuery;
use crate::state::AppState;
use crate::tenant_scope::with_data_tenant;
use storage::{SourceRepository, SubjectRepository};

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub subject_id: Option<String>,
}

fn upload_size_error(max_upload_bytes: usize) -> ApiError {
    ApiError::PayloadTooLarge(format!(
        "File exceeds the upload limit of {} bytes.",
        max_upload_bytes
    ))
}

fn multipart_error(err: MultipartError, max_upload_bytes: usize) -> ApiError {
    if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
        upload_size_error(max_upload_bytes)
    } else {
        ApiError::Invalid("multipart invalid")
    }
}

pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<serde_json::Value>>, ApiError> {
    with_data_tenant(&state, &headers, || async {
        let include = flags::enabled(&state, "source_metadata").await;
        let rows = state
            .store
            .list_sources(query.subject_id.as_deref())
            .await?;
        let mut projected = Vec::new();
        for row in rows {
            let id = row.id.clone();
            let mut value = project_source(row, include);
            attach_stages(&state, &mut value, &id).await;
            projected.push(value);
        }
        Ok(Json(projected))
    })
    .await
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let include = flags::enabled(&state, "source_metadata").await;
    let source = state
        .store
        .get_source(&id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let mut value = project_source(source, include);
    attach_stages(&state, &mut value, &id).await;
    Ok(Json(value))
}

pub async fn upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    with_data_tenant(&state, &headers, || async {
    let mut subject_id = None;
    let mut title = None;
    let mut kind = None;
    let mut file_name = None;
    let mut bytes = None;
    let mut generate_questions = false;
    let mut ocr = false;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| multipart_error(err, state.max_upload_bytes))?
    {
        let name = field.name().unwrap_or("").to_owned();
        match name.as_str() {
            "subject_id" => {
                subject_id = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::Invalid("subject_id invalid"))?,
                );
            }
            "title" => {
                title = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::Invalid("title invalid"))?,
                );
            }
            "kind" => {
                kind = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| ApiError::Invalid("kind invalid"))?,
                );
            }
            "generate_questions" => {
                let text = field
                    .text()
                    .await
                    .map_err(|_| ApiError::Invalid("generate_questions invalid"))?;
                generate_questions = text == "true";
            }
            "ocr" => {
                let text = field
                    .text()
                    .await
                    .map_err(|_| ApiError::Invalid("ocr invalid"))?;
                ocr = text == "true";
            }
            "file" => {
                file_name = field
                    .file_name()
                    .map(ToOwned::to_owned)
                    .or_else(|| Some("upload.bin".into()));
                let data = field
                    .bytes()
                    .await
                    .map_err(|err| multipart_error(err, state.max_upload_bytes))?;
                if data.len() > state.max_upload_bytes {
                    return Err(upload_size_error(state.max_upload_bytes));
                }
                bytes = Some(data.to_vec());
            }
            _ => {
                let _ = field.bytes().await;
            }
        }
    }

    let subject_id = subject_id.ok_or(ApiError::Invalid("subject_id required"))?;
    let file_name = file_name.ok_or(ApiError::Invalid("file required"))?;
    let bytes = bytes.ok_or(ApiError::Invalid("file required"))?;
    let kind = kind.unwrap_or_else(|| infer_kind(&file_name));
    let title = title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| title_from_file(&file_name));

    if state.store.get_subject(&subject_id).await?.is_none() {
        return Err(ApiError::Invalid("subject_id not found"));
    }
    let stages = flags::enabled(&state, "ingest_stages").await;
    if stages && is_image(&file_name) && !ocr {
        return Err(ApiError::Invalid("unsupported type"));
    }

    let content_hash = ingest::content_hash(&bytes);
    let mut source = state
        .store
        .create_source(NewSource {
            subject_id,
            title,
            kind,
            file_name: file_name.clone(),
            content_hash,
        })
        .await?;
    let length = bytes.len() as i64;
    state.store.set_source_bytes(&source.id, length).await?;
    source.bytes = length;
    if stages {
        state
            .store
            .set_source_options(&source.id, generate_questions, ocr)
            .await?;
    }
    let include = flags::enabled(&state, "source_metadata").await;
    let mut value = project_source(source.clone(), include);
    attach_stages(&state, &mut value, &source.id).await;

    spawn_ingest(state.clone(), source.id.clone(), bytes, file_name);
    Ok((StatusCode::CREATED, Json(value)))
    })
    .await
}

pub async fn delete_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let deleted = state.store.delete_source(&id).await?;
    if !deleted {
        return Err(ApiError::NotFound);
    }
    let dir = state.files_dir.join(&id);
    let _ = tokio::fs::remove_dir_all(dir).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn reembed(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let source = state
        .store
        .get_source(&id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let include = flags::enabled(&state, "source_metadata").await;
    spawn_reembed(state, id);
    Ok(Json(project_source(source, include)))
}

pub async fn summary(State(state): State<AppState>) -> Result<Json<LibrarySummary>, ApiError> {
    if !flags::enabled(&state, "source_metadata").await {
        return Err(ApiError::NotFound);
    }
    let (storage_used, source_count) = state.store.source_storage_summary().await?;
    Ok(Json(LibrarySummary {
        storage_used,
        storage_quota: (state.max_upload_bytes as i64).saturating_mul(10),
        source_count,
    }))
}

#[derive(serde::Serialize)]
pub struct LibrarySummary {
    pub storage_used: i64,
    pub storage_quota: i64,
    pub source_count: i64,
}

fn project_source(source: Source, include_meta: bool) -> serde_json::Value {
    let mut value = serde_json::to_value(source).unwrap_or_else(|_| serde_json::json!({}));
    if !include_meta {
        if let Some(object) = value.as_object_mut() {
            object.remove("bytes");
            object.remove("page_count");
            object.remove("author");
        }
    }
    value
}

fn infer_kind(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".pdf") || lower.ends_with(".epub") {
        "book".into()
    } else {
        "notes".into()
    }
}

fn title_from_file(file_name: &str) -> String {
    std::path::Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name)
        .to_owned()
}

fn is_image(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg")
}

async fn attach_stages(state: &AppState, value: &mut serde_json::Value, source_id: &str) {
    if !flags::enabled(state, "ingest_stages").await {
        return;
    }
    let stages = state
        .store
        .list_source_stages(source_id)
        .await
        .unwrap_or_default();
    if let Some(object) = value.as_object_mut() {
        object.insert("stages".into(), serde_json::json!(stages));
    }
}

#[derive(Debug, Deserialize)]
pub struct ImportQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn imports(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ImportQuery>,
) -> Result<Json<study_core::Page<serde_json::Value>>, ApiError> {
    if !flags::enabled(&state, "import_history").await {
        return Err(ApiError::NotFound);
    }
    let page = PageQuery::parse(query.limit, query.offset)?;
    with_data_tenant(&state, &headers, || async {
        let (items, has_more) = state.store.list_imports(page.limit, page.offset).await?;
        Ok(Json(study_core::Page {
            items: items
                .into_iter()
                .map(|row| serde_json::to_value(row).unwrap_or_else(|_| serde_json::json!({})))
                .collect(),
            limit: page.limit,
            offset: page.offset,
            has_more,
        }))
    })
    .await
}

#[derive(Debug, Deserialize)]
struct UrlImport {
    subject_id: String,
    url: String,
    title: Option<String>,
}

pub async fn import_url(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Bytes), ApiError> {
    if !flags::enabled(&state, "url_import").await {
        return Err(ApiError::NotFound);
    }
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(ToOwned::to_owned);
    if let Some(key) = key {
        let (status, bytes) = idempotency::execute(
            &state.store,
            "POST",
            "/sources/url",
            &key,
            &body,
            || {
                let state = state.clone();
                let headers = headers.clone();
                let body = body.clone();
                async move { url_import_body(&state, &headers, &body).await }
            },
        )
        .await?;
        return Ok((status, Bytes::from(bytes)));
    }
    let (status, bytes) = url_import_body(&state, &headers, &body).await?;
    Ok((status, Bytes::from(bytes)))
}

async fn url_import_body(
    state: &AppState,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<(StatusCode, Vec<u8>), ApiError> {
    let parsed: UrlImport =
        serde_json::from_slice(body).map_err(|_| ApiError::Invalid("url required"))?;
    if parsed.subject_id.trim().is_empty() {
        return Err(ApiError::Invalid("subject_id required"));
    }
    let allow_private = state
        .allow_private_url_fetch
        .load(std::sync::atomic::Ordering::Relaxed);
    let outcome = with_data_tenant(state, headers, || async {
        if state.store.get_subject(&parsed.subject_id).await?.is_none() {
            return Err(ApiError::NotFound);
        }
        let fetched = crate::url_fetch::fetch_study_file(
            &parsed.url,
            parsed.title.clone(),
            state.max_upload_bytes,
            allow_private,
        )
        .await?;
        let file_name_for_hash = format!("file.{}", fetched.extension);
        let content_hash = ingest::content_hash(&fetched.bytes);
        let source = match state
            .store
            .create_source(NewSource {
                subject_id: parsed.subject_id.clone(),
                title: fetched.title.clone(),
                kind: infer_kind(&file_name_for_hash),
                file_name: "pending".into(),
                content_hash,
            })
            .await
        {
            Ok(source) => source,
            Err(storage::StorageError::Conflict) => return Err(ApiError::Conflict),
            Err(err) => return Err(err.into()),
        };
        let file_name = format!("{}.{}", source.id, fetched.extension);
        state
            .store
            .set_source_file_name(&source.id, &file_name)
            .await?;
        let length = fetched.bytes.len() as i64;
        state.store.set_source_bytes(&source.id, length).await?;
        let mut source = source;
        source.file_name = file_name.clone();
        source.bytes = length;
        let _ = state
            .store
            .update_source_status(&source.id, "pending", 0, None)
            .await;
        let include = flags::enabled(state, "source_metadata").await;
        let value = project_source(source.clone(), include);
        spawn_ingest(
            state.clone(),
            source.id,
            fetched.bytes,
            file_name,
        );
        let bytes = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
        Ok((StatusCode::CREATED, bytes))
    })
    .await?;
    Ok(outcome)
}

pub async fn cancel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !flags::enabled(&state, "ingest_stages").await {
        return Err(ApiError::NotFound);
    }
    with_data_tenant(&state, &headers, || async {
        let source = state
            .store
            .get_source(&id)
            .await?
            .ok_or(ApiError::NotFound)?;
        if source.status == "ready" {
            return Err(ApiError::Conflict);
        }
        if source.status != "failed" {
            state.store.request_source_cancel(&id).await?;
            state
                .store
                .update_source_status(&id, "failed", 0, Some("cancelled".into()))
                .await?;
            if flags::enabled(&state, "jobs").await {
                if let Ok(jobs) = state.store.jobs_for_resource("sources", &id).await {
                    if let Some(job) = jobs.into_iter().rev().find(|job| job.job.kind == "ingest") {
                        let _ = state
                            .store
                            .update_job(&job.job.id, "cancelled", job.job.progress, Some("cancelled".into()), true)
                            .await;
                    }
                }
            }
        }
        Ok(Json(serde_json::json!({ "id": id, "status": "failed" })))
    })
    .await
}

pub async fn retry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !flags::enabled(&state, "ingest_stages").await {
        return Err(ApiError::NotFound);
    }
    with_data_tenant(&state, &headers, || async {
        let source = state
            .store
            .get_source(&id)
            .await?
            .ok_or(ApiError::NotFound)?;
        let stages = state.store.list_source_stages(&id).await?;
        let Some(failed) = stages.iter().find(|stage| stage.status == "failed") else {
            return Err(ApiError::Conflict);
        };
        state.store.reset_stages_from(&id, &failed.name).await?;
        state.store.clear_source_cancel(&id).await?;
        state
            .store
            .update_source_status(&id, "processing", source.progress, None)
            .await?;
        spawn_resume(state.clone(), id.clone(), source.file_name.clone(), failed.name.clone());
        let include = flags::enabled(&state, "source_metadata").await;
        let mut value = project_source(source, include);
        attach_stages(&state, &mut value, &id).await;
        Ok(Json(value))
    })
    .await
}
