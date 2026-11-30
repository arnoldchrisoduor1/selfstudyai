use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use study_core::Job;

use crate::auth_context::optional_user;
use crate::error::ApiError;
use crate::flags;
use crate::state::AppState;

pub async fn get_one(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Job>, ApiError> {
    if !flags::enabled(&state, "jobs").await {
        return Err(ApiError::NotFound);
    }
    let caller = optional_user(&state, &headers).await.map(|user| user.user_id);
    let Some(row) = state.store.get_job(&id).await? else {
        return Err(ApiError::NotFound);
    };
    let visible = match (&row.user_id, &caller) {
        (None, None) => true,
        (Some(owner), Some(user)) => owner == user,
        _ => false,
    };
    if !visible {
        return Err(ApiError::NotFound);
    }
    Ok(Json(row.job))
}
