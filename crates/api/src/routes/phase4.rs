use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::Value;

use crate::error::ApiError;
use crate::phase4::{self, InferenceModeBody, InferenceModeView};
use crate::state::AppState;
use storage::QuestionRepository;
use study_core::Page;

#[derive(Debug, Deserialize)]
pub struct SessionListQuery {
    pub subject_id: Option<String>,
    pub status: Option<String>,
    pub pass: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct RecommendationQuery {
    pub subject_id: String,
}

pub async fn get_inference_mode(
    State(state): State<AppState>,
) -> Result<Json<InferenceModeView>, ApiError> {
    Ok(Json(phase4::get_inference_mode(&state).await?))
}

pub async fn put_inference_mode(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<InferenceModeBody>,
) -> Result<Json<InferenceModeView>, ApiError> {
    Ok(Json(
        phase4::put_inference_mode(&state, &headers, body).await?,
    ))
}

pub async fn test_inference_mode(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(
        phase4::test_inference_mode(&state, &headers).await?,
    ))
}

pub async fn search_answer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(
        phase4::search_answer(&state, &headers, body).await?,
    ))
}

#[allow(dead_code)]
pub async fn finished_sessions(
    State(state): State<AppState>,
    Query(query): Query<SessionListQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let page = crate::page::PageQuery::parse(query.limit, query.offset)?;
    Ok(Json(
        phase4::finished_sessions(
            &state,
            query.subject_id.as_deref(),
            query.pass,
            page.limit,
            page.offset,
        )
        .await?,
    ))
}

pub async fn retake(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let session = phase4::retake(&state, &id).await?;
    Ok((
        StatusCode::CREATED,
        Json(phase4::decorate_session(&state, &session).await?),
    ))
}

pub async fn recommendation(
    State(state): State<AppState>,
    Query(query): Query<RecommendationQuery>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(
        phase4::recommendation(&state, &query.subject_id).await?,
    ))
}

pub async fn results_export(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::response::Response, ApiError> {
    use axum::response::IntoResponse;
    if !crate::flags::enabled(&state, "exam_transcript").await {
        return Err(ApiError::NotFound);
    }
    let results = crate::learning_services::test_results(&state, &id).await?;
    let mut value = serde_json::to_value(&results).unwrap_or_else(|_| serde_json::json!({}));
    decorate_results(&state, &mut value).await?;
    let mut response = Json(value).into_response();
    let headers = response.headers_mut();
    headers.insert(
        axum::http::header::CONTENT_DISPOSITION,
        axum::http::HeaderValue::from_str(&format!(
            "attachment; filename=\"test-{id}-results.json\""
        ))
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("attachment")),
    );
    Ok(response)
}

pub async fn cards_from_mistakes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if !crate::flags::enabled(&state, "exam_transcript").await {
        return Err(ApiError::NotFound);
    }
    let results = crate::learning_services::test_results(&state, &id).await?;
    let mut missed = Vec::new();
    for row in &results.per_question {
        let score = row.attempt.as_ref().map(|a| a.score).unwrap_or(0.0);
        if (score - 1.0).abs() < f32::EPSILON {
            continue;
        }
        if let Some(feedback) = row.attempt.as_ref().map(|a| &a.feedback) {
            if let Some(points) = feedback.get("missing_points").and_then(|v| v.as_array()) {
                for point in points {
                    if let Some(name) = point.as_str() {
                        missed.push(name.to_owned());
                    }
                }
                continue;
            }
        }
        missed.push(row.question.stem.clone());
    }
    missed.truncate(10);
    if missed.is_empty() {
        return Ok((
            StatusCode::CREATED,
            Json(serde_json::json!({ "question_ids": [] })),
        ));
    }
    let subject_id = results.test.subject_id.clone();
    let mut question_ids = Vec::new();
    for (index, criterion) in missed.into_iter().enumerate() {
        let created = state
            .store
            .create_questions(vec![study_core::NewQuestion {
                subject_id: subject_id.clone(),
                source_id: None,
                topic_id: None,
                kind: "written".into(),
                cognitive_level: "understand".into(),
                stem: format!("Review: {criterion}"),
                options: None,
                correct_option: None,
                model_answer: Some(criterion),
                explanation: None,
                grounding: "notes".into(),
                citations: serde_json::json!({"type":"notes","chunk_ids":["template-chunk"]}),
                is_gold: false,
                gold_status: "none".into(),
                status: "active".into(),
                generated_by: Some("cards-from-mistakes".into()),
                prompt_version: Some(format!("v1-{index}")),
            }])
            .await?;
        if let Some(question) = created.into_iter().next() {
            question_ids.push(question.id);
        }
    }
    let _ = id;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "question_ids": question_ids })),
    ))
}

pub async fn decorate_results(state: &AppState, value: &mut Value) -> Result<(), ApiError> {
    if !crate::flags::enabled(state, "exam_transcript").await {
        return Ok(());
    }
    let attempts: Vec<study_core::Attempt> = value
        .get("per_question")
        .and_then(|rows| rows.as_array())
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    row.get("attempt")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(questions) = value
        .pointer_mut("/per_question")
        .and_then(|rows| rows.as_array_mut())
    {
        let mut shaped: Vec<Value> = questions
            .iter()
            .map(|row| {
                let mut q = row.get("question").cloned().unwrap_or(serde_json::json!({}));
                if let Some(id) = row.get("question_id") {
                    if let Some(object) = q.as_object_mut() {
                        object.insert("id".into(), id.clone());
                    }
                }
                q
            })
            .collect();
        phase4::attach_rubric(&mut shaped, &attempts);
        for (index, row) in questions.iter_mut().enumerate() {
            if let Some(object) = row.as_object_mut() {
                if let Some(points) = shaped.get(index).and_then(|q| q.get("points")) {
                    object.insert("points".into(), points.clone());
                }
                if let Some(points_max) = shaped.get(index).and_then(|q| q.get("points_max")) {
                    object.insert("points_max".into(), points_max.clone());
                }
                if let Some(rubric) = shaped.get(index).and_then(|q| q.get("rubric")) {
                    object.insert("rubric".into(), rubric.clone());
                }
            }
        }
    }
    if let Some(timeline) = value
        .get_mut("integrity_timeline")
        .and_then(|rows| rows.as_array_mut())
    {
        phase4::attach_exit_durations(timeline);
    }
    Ok(())
}
