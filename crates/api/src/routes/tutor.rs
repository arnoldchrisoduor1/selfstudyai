use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use serde_json::Value;

use crate::error::ApiError;
use crate::state::AppState;
use crate::tutor_flow::{self, ActBody, AnswerBody, ChatBody, StartTutorBody};

pub async fn start(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<StartTutorBody>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(tutor_flow::start(&state, &headers, body).await?))
}

pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(tutor_flow::list_sessions(&state, &headers).await?))
}

pub async fn get_one(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(tutor_flow::get_session(&state, &headers, &id).await?))
}

pub async fn act(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ActBody>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(tutor_flow::act(&state, &headers, &id, body).await?))
}

pub async fn answer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<AnswerBody>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(tutor_flow::answer(&state, &headers, &id, body).await?))
}

pub async fn restart(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ActBody>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(tutor_flow::restart(&state, &headers, &id, body).await?))
}

pub async fn chat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ChatBody>,
) -> Result<Response, ApiError> {
    tutor_flow::chat(&state, &headers, &id, body).await
}

pub async fn simulate_block(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(tutor_flow::simulate_block(&state, &headers, &id).await?))
}
