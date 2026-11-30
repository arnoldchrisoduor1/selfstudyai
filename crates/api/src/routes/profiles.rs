use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use storage::LocalProfileRepository;
use study_core::{LocalProfile, NewLocalProfile};

use crate::error::ApiError;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/local-profiles",
    operation_id = "profiles_list",
    responses(
        (status = 200, description = "JSON array. This route does not use the Page envelope.", body = [crate::openapi::LocalProfileSchema])
    )
)]
pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<LocalProfile>>, ApiError> {
    let rows = state.store.list_profiles().await?;
    Ok(Json(rows))
}

#[utoipa::path(
    get,
    path = "/local-profiles/{id}",
    operation_id = "profiles_get",
    params(("id" = String, Path, description = "Profile id")),
    responses(
        (status = 200, description = "Profile", body = crate::openapi::LocalProfileSchema),
        (status = 404, description = "Missing profile", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<LocalProfile>, ApiError> {
    state
        .store
        .get_profile(&id)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

#[utoipa::path(
    post,
    path = "/local-profiles",
    operation_id = "profiles_create",
    request_body = crate::openapi::NewLocalProfileSchema,
    responses(
        (status = 201, description = "Created", body = crate::openapi::LocalProfileSchema),
        (status = 400, description = "Invalid profile", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewLocalProfile>,
) -> Result<(StatusCode, Json<LocalProfile>), ApiError> {
    let created = state.store.create_profile(body).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    patch,
    path = "/local-profiles/{id}",
    operation_id = "profiles_update",
    params(("id" = String, Path, description = "Profile id")),
    request_body = crate::openapi::NewLocalProfileSchema,
    responses(
        (status = 200, description = "Updated", body = crate::openapi::LocalProfileSchema),
        (status = 400, description = "Invalid profile", body = crate::openapi::ApiErrorBody),
        (status = 404, description = "Missing profile", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<NewLocalProfile>,
) -> Result<Json<LocalProfile>, ApiError> {
    state
        .store
        .update_profile(&id, body)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

#[utoipa::path(
    delete,
    path = "/local-profiles/{id}",
    operation_id = "profiles_delete",
    params(("id" = String, Path, description = "Profile id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "Missing profile", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn delete_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    if state.store.delete_profile(&id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}
