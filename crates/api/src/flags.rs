use storage::with_tenant_user;

use crate::state::AppState;

pub const REGISTRY: &[&str] = &[
    "openapi_export",
    "jobs",
    "audit_log",
    "outbox",
    "source_metadata",
    "import_history",
    "url_import",
    "ingest_stages",
    "subject_taxonomy",
    "review_load",
    "fsrs_model",
    "flashcard_ratings",
    "exam_plan",
    "curriculum",
    "gold_stats",
    "knowledge_score",
    "retention_series",
    "deck_export",
    "inference_mode",
    "quiz_sessions",
    "test_list",
    "exam_transcript",
    "streak_milestones",
    "cited_answers",
    "sync_status",
    "credits_plan",
    "points_breakdown",
    "study_time",
    "reporting_window",
    "activity_feed",
    "analytics_export",
    "tutor_mode",
];

pub async fn enabled(state: &AppState, name: &str) -> bool {
    if !REGISTRY.contains(&name) {
        tracing::warn!(name, "unregistered feature flag");
        return false;
    }
    match state.store.flag_enabled(name).await {
        Ok(value) => value,
        Err(err) => {
            tracing::error!(error = %err, name, "feature flag read failed");
            false
        }
    }
}

pub async fn resolved(state: &AppState, user_id: Option<String>) -> Result<Vec<(String, bool)>, storage::StorageError> {
    with_tenant_user(user_id, state.store.resolved_flags(REGISTRY)).await
}
