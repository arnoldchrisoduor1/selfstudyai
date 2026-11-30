use axum::extract::State;
use axum::Json;
use serde::Serialize;
use storage::Repository;

use crate::state::AppState;

#[derive(Serialize, utoipa::ToSchema)]
pub struct HealthResponse {
    pub status: &'static str,
}

#[utoipa::path(
    get,
    path = "/healthz",
    operation_id = "health",
    responses((status = 200, description = "Process is up", body = HealthResponse))
)]
pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    tracing::debug!(backend = state.store.backend(), "health check");
    Json(HealthResponse { status: "ok" })
}
