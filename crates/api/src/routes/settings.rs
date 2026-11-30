use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use storage::SettingRepository;
use study_core::{NewSetting, Setting};

use crate::error::ApiError;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/settings",
    operation_id = "settings_list",
    responses(
        (status = 200, description = "JSON array. This route does not use the Page envelope.", body = [crate::openapi::SettingSchema])
    )
)]
pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<Setting>>, ApiError> {
    let rows = state.store.list_settings().await?;
    Ok(Json(rows))
}

#[utoipa::path(
    get,
    path = "/settings/{id}",
    operation_id = "settings_get",
    params(("id" = String, Path, description = "Setting id")),
    responses(
        (status = 200, description = "Setting", body = crate::openapi::SettingSchema),
        (status = 404, description = "Missing setting", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Setting>, ApiError> {
    state
        .store
        .get_setting(&id)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

#[utoipa::path(
    post,
    path = "/settings",
    operation_id = "settings_create",
    request_body = crate::openapi::NewSettingSchema,
    responses(
        (status = 201, description = "Created", body = crate::openapi::SettingSchema),
        (status = 400, description = "Invalid setting", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewSetting>,
) -> Result<(StatusCode, Json<Setting>), ApiError> {
    let created = state.store.create_setting(body).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    patch,
    path = "/settings/{id}",
    operation_id = "settings_update",
    params(("id" = String, Path, description = "Setting id")),
    request_body = crate::openapi::NewSettingSchema,
    responses(
        (status = 200, description = "Updated", body = crate::openapi::SettingSchema),
        (status = 400, description = "Invalid setting", body = crate::openapi::ApiErrorBody),
        (status = 404, description = "Missing setting", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<NewSetting>,
) -> Result<Json<Setting>, ApiError> {
    state
        .store
        .update_setting(&id, body)
        .await?
        .map(Json)
        .ok_or(ApiError::NotFound)
}

#[utoipa::path(
    delete,
    path = "/settings/{id}",
    operation_id = "settings_delete",
    params(("id" = String, Path, description = "Setting id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "Missing setting", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn delete_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    if state.store.delete_setting(&id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}
