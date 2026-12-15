use axum::extract::{Path, State};
use axum::Json;
use serde::Serialize;
use storage::{ChunkRepository, SourceRepository, TopicRepository};

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ChunkAnchorResponse {
    pub source_id: String,
    pub source_title: String,
    pub topic_title: String,
    pub page_start: Option<u32>,
    pub page_end: Option<u32>,
    pub page_ref: Option<String>,
}

pub async fn anchor(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ChunkAnchorResponse>, ApiError> {
    let chunk = state
        .store
        .get_chunk(&id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let source = state
        .store
        .get_source(&chunk.source_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let topic = state
        .store
        .get_topic(&chunk.topic_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let (page_start, page_end) = page_span_from_ref(chunk.page_ref.as_deref());
    Ok(Json(ChunkAnchorResponse {
        source_id: source.id,
        source_title: source.title,
        topic_title: topic.title,
        page_start,
        page_end,
        page_ref: chunk.page_ref,
    }))
}

fn page_span_from_ref(page_ref: Option<&str>) -> (Option<u32>, Option<u32>) {
    let Some(page_ref) = page_ref else {
        return (None, None);
    };
    let Some(page) = parse_page_number(page_ref) else {
        return (None, None);
    };
    (Some(page), Some(page))
}

fn parse_page_number(page_ref: &str) -> Option<u32> {
    let trimmed = page_ref.trim();
    let rest = trimmed
        .strip_prefix("Page ")
        .or_else(|| trimmed.strip_prefix("page "))
        .unwrap_or(trimmed);
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_page_ref_label() {
        assert_eq!(parse_page_number("Page 118"), Some(118));
        assert_eq!(page_span_from_ref(Some("Page 42")), (Some(42), Some(42)));
    }
}