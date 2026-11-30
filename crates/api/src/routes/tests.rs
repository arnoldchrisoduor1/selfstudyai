use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::Value;
use study_core::{NewIntegrityEvent, SubmitAnswer, TestConfig};

use crate::error::ApiError;
use crate::flags;
use crate::learning_services::{
    create_test, expire_test, get_test_detail, ingest_integrity_event, list_tests, start_test,
    submit_test, submit_test_answer, test_results,
};
use crate::phase4;
use crate::routes::learning::SubjectQuery;
use crate::routes::phase4 as phase4_routes;
use crate::state::AppState;
use storage::AttemptRepository;

#[derive(Debug, Deserialize)]
pub struct CreateTestBody {
    #[serde(flatten)]
    pub config: TestConfig,
    pub title: Option<String>,
    pub format: Option<String>,
}

pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<CreateTestBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let test = create_test(&state, body.config).await?;
    phase4::apply_test_create_fields(
        &state,
        &test.id,
        &test.subject_id,
        body.title.as_deref(),
        body.format.as_deref(),
    )
    .await?;
    let mut value = serde_json::to_value(&test).unwrap_or(Value::Null);
    let mut rows = vec![value];
    phase4::decorate_test_list(&state, &mut rows).await?;
    value = rows.pop().unwrap_or(Value::Null);
    Ok((StatusCode::CREATED, Json(value)))
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<SubjectQuery>,
) -> Result<Json<Value>, ApiError> {
    let tests = list_tests(&state, query.subject_id.as_deref()).await?;
    let mut rows: Vec<Value> = tests
        .into_iter()
        .map(|test| serde_json::to_value(test).unwrap_or(Value::Null))
        .collect();
    phase4::decorate_test_list(&state, &mut rows).await?;
    Ok(Json(Value::Array(rows)))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let detail = get_test_detail(&state, &id).await?;
    let mut value = serde_json::to_value(&detail).unwrap_or(Value::Null);
    if flags::enabled(&state, "test_list").await {
        let answered = state
            .store
            .list_attempts_for_test(&id)
            .await
            .map(|rows| rows.len())
            .unwrap_or(0);
        if let Some(object) = value.as_object_mut() {
            object.insert("answered_count".into(), serde_json::json!(answered));
        }
    }
    if flags::enabled(&state, "exam_transcript").await {
        if let Some(questions) = value
            .get_mut("questions")
            .and_then(|rows| rows.as_array_mut())
        {
            for question in questions {
                let kind = question
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("mcq");
                let criteria = if kind == "mcq" {
                    serde_json::json!(["correct option"])
                } else {
                    serde_json::json!([])
                };
                if let Some(object) = question.as_object_mut() {
                    object.insert("criteria".into(), criteria);
                }
            }
        }
    }
    Ok(Json(value))
}

pub async fn start(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<study_core::FinalTest>, ApiError> {
    Ok(Json(start_test(&state, &id).await?))
}

pub async fn answer(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<SubmitAnswer>,
) -> Result<Json<crate::learning_services::AnswerWithLeakGuard>, ApiError> {
    Ok(Json(submit_test_answer(&state, &id, body).await?))
}

pub async fn submit(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<study_core::FinalTest>, ApiError> {
    Ok(Json(submit_test(&state, &id).await?))
}

pub async fn expire(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<study_core::FinalTest>, ApiError> {
    Ok(Json(expire_test(&state, &id).await?))
}

pub async fn integrity_events(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<NewIntegrityEvent>,
) -> Result<(StatusCode, Json<study_core::IntegrityEvent>), ApiError> {
    let event = ingest_integrity_event(&state, &id, body).await?;
    Ok((StatusCode::CREATED, Json(event)))
}

pub async fn results(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let results = test_results(&state, &id).await?;
    let mut value = serde_json::to_value(&results).unwrap_or(Value::Null);
    phase4_routes::decorate_results(&state, &mut value).await?;
    Ok(Json(value))
}
