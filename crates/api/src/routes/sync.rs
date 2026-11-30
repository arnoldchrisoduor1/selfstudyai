use axum::{extract::State, http::HeaderMap, Json};
use storage::SyncEngine;
use study_core::{SyncPullRequest, SyncPullResponse, SyncPushRequest, SyncPushResponse};

use crate::auth_context::current_user;
use crate::error::ApiError;
use crate::phase5;
use crate::state::AppState;

pub async fn status(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<study_core::SyncStatus>, ApiError> {
    Ok(Json(phase5::build_sync_status(&state, &headers).await?))
}

pub async fn pull(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SyncPullRequest>,
) -> Result<Json<SyncPullResponse>, ApiError> {
    let user = current_user(&state, &headers).await?;
    let mut resp = state
        .store
        .pull(
            &user.user_id,
            body.cursor.as_deref(),
            body.limit.unwrap_or(100),
        )
        .await?;
    if !crate::flags::enabled(&state, "subject_taxonomy").await {
        for record in &mut resp.records {
            if record.table == "subjects" {
                if let Some(object) = record.payload.as_object_mut() {
                    object.remove("category");
                    object.remove("level");
                    object.remove("archived");
                }
            }
        }
    }
    if !crate::flags::enabled(&state, "exam_plan").await {
        for record in &mut resp.records {
            if record.table == "subjects" {
                if let Some(object) = record.payload.as_object_mut() {
                    object.remove("exam_on");
                }
            }
        }
    }
    if !crate::flags::enabled(&state, "gold_stats").await {
        for record in &mut resp.records {
            if record.table == "questions" {
                if let Some(object) = record.payload.as_object_mut() {
                    object.remove("gold_at");
                }
            }
        }
    }
    phase5::record_sync_cursor(
        &state,
        &user.user_id,
        &body.device_id,
        body.cursor.as_deref(),
        body.cursor.is_some(),
    )
    .await?;
    Ok(Json(resp))
}

pub async fn push(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SyncPushRequest>,
) -> Result<Json<SyncPushResponse>, ApiError> {
    let user = current_user(&state, &headers).await?;
    let device_id = body.device_id.clone();
    let resp = state.store.push(&user.user_id, body).await?;
    state.store.recompute_card_states(&user.user_id).await?;
    phase5::record_sync_cursor(&state, &user.user_id, &device_id, None, false).await?;
    Ok(Json(resp))
}