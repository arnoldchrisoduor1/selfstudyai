use axum::extract::State;
use axum::Json;

use crate::error::ApiError;
use crate::flags;
use crate::openapi::{self, spec};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/openapi.json",
    operation_id = "openapi_document",
    responses(
        (status = 200, description = "OpenAPI 3.1 document"),
        (status = 404, description = "openapi_export is off", body = openapi::ApiErrorBody)
    )
)]
pub async fn document(
    State(state): State<AppState>,
) -> Result<Json<utoipa::openapi::OpenApi>, ApiError> {
    if !flags::enabled(&state, "openapi_export").await {
        return Err(ApiError::NotFound);
    }
    Ok(Json(spec()))
}
