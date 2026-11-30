use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use study_core::LearningSettingsPatch;

use crate::error::ApiError;
use crate::flags;
use crate::learning_services::{
    backfill, build_dashboard, due_queue, get_resolved_settings, list_daily_activity,
    patch_learning_settings, points_ledger, streak_info,
};
use crate::review_load;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct SubjectQuery {
    pub subject_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LedgerQuery {
    pub limit: Option<u32>,
}

pub async fn get_settings(
    State(state): State<AppState>,
    Query(query): Query<SubjectQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let resolved = get_resolved_settings(&state, query.subject_id.as_deref()).await?;
    let mut value = review_load::project_settings(&state, query.subject_id.as_deref(), resolved).await?;
    crate::phase5::decorate_learning_settings(&state, &mut value).await?;
    Ok(Json(value))
}

pub async fn patch_settings(
    State(state): State<AppState>,
    Query(query): Query<SubjectQuery>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::phase5::apply_semester_patch(&state, query.subject_id.as_deref(), &body).await?;
    let patch: LearningSettingsPatch = serde_json::from_value(body.clone())
        .map_err(|_| ApiError::Invalid("invalid settings"))?;
    let resolved =
        patch_learning_settings(&state, query.subject_id.as_deref(), patch).await?;
    review_load::apply_fsrs_patch(&state, query.subject_id.as_deref(), &body).await?;
    let resolved = get_resolved_settings(&state, query.subject_id.as_deref()).await.unwrap_or(resolved);
    let mut value = review_load::project_settings(&state, query.subject_id.as_deref(), resolved).await?;
    crate::phase5::decorate_learning_settings(&state, &mut value).await?;
    Ok(Json(value))
}

pub async fn reset_fsrs(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(review_load::reset_fsrs(&state).await?))
}

pub async fn optimize(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    if !flags::enabled(&state, "fsrs_model").await {
        return Err(ApiError::NotFound);
    }
    if !flags::enabled(&state, "jobs").await {
        return Err(ApiError::Invalid("jobs flag is off"));
    }
    let _ = (headers, body);
    if let Some(existing) = state.store.open_optimize_job().await? {
        return Ok((StatusCode::ACCEPTED, Json(serde_json::json!({ "job_id": existing }))));
    }
    let user_id = storage::tenant_user_id();
    let job = state
        .store
        .insert_job(user_id, "optimize", "settings", "fsrs")
        .await?;
    review_load::spawn_optimize(state, job.id.clone());
    Ok((StatusCode::ACCEPTED, Json(serde_json::json!({ "job_id": job.id }))))
}

#[derive(Debug, Deserialize)]
pub struct ForecastQuery {
    pub days: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ProjectionQuery {
    pub desired_retention: Option<f64>,
}

pub async fn forecast(
    State(state): State<AppState>,
    Query(query): Query<ForecastQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !flags::enabled(&state, "review_load").await {
        return Err(ApiError::NotFound);
    }
    let days = query.days.unwrap_or(7);
    if !(1..=7).contains(&days) {
        return Err(ApiError::Invalid("days must be 1..=7"));
    }
    Ok(Json(review_load::forecast(&state, days as u32).await?))
}

pub async fn projection(
    State(state): State<AppState>,
    Query(query): Query<ProjectionQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if !flags::enabled(&state, "review_load").await {
        return Err(ApiError::NotFound);
    }
    let requested = query
        .desired_retention
        .ok_or(ApiError::Invalid("desired_retention must be 0.7..=0.99"))?;
    Ok(Json(review_load::projection(&state, requested).await?))
}

pub async fn next_batch(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(review_load::next_batch(&state).await?))
}

pub async fn get_due_queue(
    State(state): State<AppState>,
    Query(query): Query<SubjectQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if flags::enabled(&state, "review_load").await {
        return Ok(Json(
            review_load::due_object(&state, query.subject_id.as_deref()).await?,
        ));
    }
    Ok(Json(serde_json::to_value(due_queue(&state, query.subject_id.as_deref()).await?).unwrap_or(serde_json::json!([]))))
}

pub async fn dashboard(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let dashboard = build_dashboard(&state).await?;
    let mut value = serde_json::to_value(&dashboard).unwrap_or_else(|_| serde_json::json!({}));
    if flags::enabled(&state, "review_load").await {
        let object = review_load::due_object(&state, None).await?;
        let minutes = object
            .get("estimated_review_minutes")
            .and_then(|item| item.as_u64())
            .unwrap_or(0) as u32;
        let subjects = object
            .get("subjects_due")
            .and_then(|item| item.as_u64())
            .unwrap_or(0) as usize;
        review_load::dashboard_extra(&mut value, minutes, subjects);
    }
    crate::phase3::decorate_dashboard(&state, &mut value).await?;
    crate::phase4::decorate_streak(&state, &mut value).await?;
    Ok(Json(value))
}

pub async fn ledger(
    State(state): State<AppState>,
    Query(query): Query<LedgerQuery>,
) -> Result<Json<Vec<study_core::PointsLedgerEntry>>, ApiError> {
    let limit = query.limit.unwrap_or(50).min(500);
    Ok(Json(points_ledger(&state, limit).await?))
}

pub async fn streak(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let streak = streak_info(&state).await?;
    let mut value = serde_json::json!({ "streak": streak });
    crate::phase4::decorate_streak(&state, &mut value).await?;
    Ok(Json(
        value
            .get("streak")
            .cloned()
            .unwrap_or_else(|| serde_json::to_value(streak).unwrap_or(serde_json::json!({}))),
    ))
}

pub async fn daily_activity(
    State(state): State<AppState>,
    Query(query): Query<ActivityQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mut rows = serde_json::to_value(
        list_daily_activity(&state, query.from.as_deref(), query.to.as_deref()).await?,
    )
    .unwrap_or_else(|_| serde_json::json!([]));
    crate::phase3::decorate_activity(&state, &mut rows).await?;
    Ok(Json(rows))
}

pub async fn run_backfill(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let created = backfill(&state).await?;
    Ok((
        StatusCode::OK,
        Json(serde_json::json!({ "card_states_created": created })),
    ))
}