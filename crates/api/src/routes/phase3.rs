use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;
use serde_json::Value;

use crate::audit;
use crate::auth_context::optional_user;
use crate::error::ApiError;
use crate::phase3;
use crate::state::AppState;
use storage::with_tenant_user;

#[derive(Debug, Deserialize)]
pub struct PreviewBody {
    pub question_id: String,
}

#[derive(Debug, Deserialize)]
pub struct SubjectQuery {
    pub subject_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LapseQuery {
    pub lapses: Option<bool>,
}

pub async fn preview(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<PreviewBody>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::preview(&state, &id, &body.question_id).await?))
}

pub async fn bury(
    State(state): State<AppState>,
    Path(question_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::bury(&state, &question_id).await?))
}

pub async fn clear_override(
    State(state): State<AppState>,
    Query(query): Query<SubjectQuery>,
) -> Result<Json<Value>, ApiError> {
    let subject_id = query.subject_id.ok_or(ApiError::Invalid("subject_id required"))?;
    Ok(Json(phase3::clear_override(&state, &subject_id).await?))
}

pub async fn upcoming(
    State(state): State<AppState>,
    Query(query): Query<SubjectQuery>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::upcoming(&state, query.subject_id.as_deref()).await?))
}

pub async fn concepts(
    State(state): State<AppState>,
    Query(query): Query<SubjectQuery>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::concepts(&state, query.subject_id.as_deref()).await?))
}

pub async fn syllabus(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<LapseQuery>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::syllabus(&state, &id, query.lapses.unwrap_or(false)).await?))
}

pub async fn progress(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::progress(&state, &id).await?))
}

pub async fn resume(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::resume(&state, &id).await?))
}

pub async fn retention(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase3::retention(&state).await?))
}

pub async fn deck(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SubjectQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let user = optional_user(&state, &headers).await;
    let user_id = user.as_ref().map(|row| row.user_id.clone());
    let subject_id = query.subject_id.clone();
    let value = with_tenant_user(user_id.clone(), phase3::deck(&state, subject_id.as_deref())).await?;
    audit::record(&state, &headers, user_id, "export", subject_id).await;
    let mut response = Json(value).into_response();
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"deck.json\""),
    );
    Ok((StatusCode::OK, response))
}
