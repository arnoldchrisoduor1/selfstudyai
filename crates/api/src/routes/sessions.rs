use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::Value;
use study_core::{NewStudySession, OverrideGrade, SubmitAnswer};

use crate::auth_context::optional_user;
use crate::error::ApiError;
use crate::flags;
use crate::learning_services::override_attempt_learning;
use crate::phase4::{self, SessionKinds};
use crate::routes::phase4 as phase4_routes;
use crate::services::{
    create_or_resume_session, fetch_burst, submit_answer, AnswerResponse, BurstResponse,
};
use crate::state::AppState;
use storage::StudySessionRepository;

#[derive(Debug, Deserialize)]
pub struct CreateSessionBody {
    pub subject_id: String,
    pub scope: study_core::SessionScope,
    pub grounding_mode: String,
    pub burst_size: Option<u32>,
    pub mode: Option<String>,
    pub resume_session_id: Option<String>,
    pub kinds: Option<SessionKinds>,
    pub weak_only: Option<bool>,
    pub application_pct: Option<u8>,
    pub estimated_minutes: Option<u32>,
}

pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<CreateSessionBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut scope = body.scope;
    let quiz_scope = phase4::merge_quiz_scope(
        &state,
        &body.subject_id,
        &mut scope,
        body.kinds,
        body.weak_only,
        body.application_pct,
        body.estimated_minutes,
    )
    .await?;
    let input = NewStudySession {
        subject_id: body.subject_id,
        scope,
        grounding_mode: body.grounding_mode,
        burst_size: body.burst_size,
        mode: body.mode,
    };
    let session = create_or_resume_session(&state, input, body.resume_session_id).await?;
    let session = if flags::enabled(&state, "quiz_sessions").await {
        state
            .store
            .update_session_scope(&session.id, quiz_scope)
            .await?
            .unwrap_or(session)
    } else {
        session
    };
    Ok((
        StatusCode::CREATED,
        Json(phase4::decorate_session(&state, &session).await?),
    ))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let session = state
        .store
        .get_session(&id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(phase4::decorate_session(&state, &session).await?))
}

pub async fn end(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let session = state
        .store
        .end_session(&id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(phase4::decorate_session(&state, &session).await?))
}

pub async fn next_burst(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<BurstResponse>, ApiError> {
    let cloud_user = optional_user(&state, &headers).await;
    Ok(Json(
        fetch_burst(&state, &id, cloud_user.as_ref()).await?,
    ))
}

pub async fn answer(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<SubmitAnswer>,
) -> Result<Json<AnswerResponse>, ApiError> {
    let body = body.normalized().map_err(ApiError::Invalid)?;
    let response = submit_answer(
        &state,
        &id,
        &body.question_id,
        body.answer_text,
        body.selected_option,
        body.time_taken_ms,
        body.rating,
    )
    .await?;
    let _ = phase4::maybe_finish_session(&state, &id).await;
    Ok(Json(response))
}

pub async fn override_grade(
    State(state): State<AppState>,
    Path((session_id, attempt_id)): Path<(String, String)>,
    Json(body): Json<OverrideGrade>,
) -> Result<Json<study_core::Attempt>, ApiError> {
    let _session = state
        .store
        .get_session(&session_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let body = body.normalized().map_err(ApiError::Invalid)?;
    let score = body.score.unwrap_or(0.0);
    Ok(Json(
        override_attempt_learning(&state, &attempt_id, &body.verdict, score).await?,
    ))
}

pub async fn list_open(
    State(state): State<AppState>,
    Query(query): Query<phase4_routes::SessionListQuery>,
) -> Result<Json<Value>, ApiError> {
    if flags::enabled(&state, "quiz_sessions").await
        && query.status.as_deref() == Some("finished")
    {
        let page = crate::page::PageQuery::parse(query.limit, query.offset)?;
        let page_body = phase4::finished_sessions(
            &state,
            query.subject_id.as_deref(),
            query.pass,
            page.limit,
            page.offset,
        )
        .await?;
        return Ok(Json(
            serde_json::to_value(page_body).unwrap_or(Value::Null),
        ));
    }
    let subject_id = query
        .subject_id
        .ok_or(ApiError::Invalid("subject_id required"))?;
    let sessions = state.store.list_open_sessions(&subject_id).await?;
    if !flags::enabled(&state, "quiz_sessions").await {
        return Ok(Json(serde_json::to_value(sessions).unwrap_or(Value::Null)));
    }
    let mut rows = Vec::with_capacity(sessions.len());
    for session in sessions {
        rows.push(phase4::decorate_session(&state, &session).await?);
    }
    Ok(Json(Value::Array(rows)))
}
