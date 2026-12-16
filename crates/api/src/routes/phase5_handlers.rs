use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::Value;

use crate::error::ApiError;
use crate::page::PageQuery;
use crate::phase5;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct RangeQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PageQueryParams {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub async fn analytics_window(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase5::analytics_window(&state).await?))
}

pub async fn study_time(
    State(state): State<AppState>,
    Query(query): Query<RangeQuery>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(
        phase5::study_time(&state, query.from.as_deref(), query.to.as_deref()).await?,
    ))
}

pub async fn quiz_insights(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(phase5::quiz_insights(&state).await?))
}

pub async fn points_breakdown(
    State(state): State<AppState>,
    Query(query): Query<RangeQuery>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(
        phase5::points_breakdown(&state, query.from.as_deref(), query.to.as_deref()).await?,
    ))
}

pub async fn activity(
    State(state): State<AppState>,
    Query(query): Query<PageQueryParams>,
) -> Result<Json<Value>, ApiError> {
    let page = PageQuery::parse(query.limit, query.offset)?;
    Ok(Json(
        serde_json::to_value(phase5::activity_feed(&state, page.limit, page.offset).await?)
            .unwrap_or(Value::Null),
    ))
}

pub async fn analytics_export(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<RangeQuery>,
) -> Result<axum::response::Response, ApiError> {
    use axum::response::IntoResponse;
    let (filename, body) = phase5::analytics_export(
        &state,
        &headers,
        query.from.as_deref(),
        query.to.as_deref(),
    )
    .await?;
    let mut response = Json(body).into_response();
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        header::HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            .unwrap_or_else(|_| header::HeaderValue::from_static("attachment")),
    );
    let _ = StatusCode::OK;
    Ok(response)
}
