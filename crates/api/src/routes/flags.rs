use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::auth_context::optional_user;
use crate::error::ApiError;
use crate::flags;
use crate::state::AppState;

#[derive(Serialize)]
pub struct FlagsResponse {
    pub flags: Map<String, Value>,
}

#[utoipa::path(
    get,
    path = "/flags",
    operation_id = "flags_list",
    responses((status = 200, description = "Install flags, with the signed-in user override when a session is present", body = crate::openapi::FlagsSchema))
)]
pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<FlagsResponse>, ApiError> {
    let user_id = optional_user(&state, &headers).await.map(|user| user.user_id);
    let rows = flags::resolved(&state, user_id).await?;
    let mut flags = Map::new();
    for (name, enabled) in rows {
        flags.insert(name, Value::Bool(enabled));
    }
    Ok(Json(FlagsResponse { flags }))
}
