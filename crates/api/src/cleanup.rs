use storage::Store;

pub async fn run_startup_cleanup(store: &Store) {
    match store.run_cleanup_v1_if_needed().await {
        Ok(Some(counts)) => {
            tracing::info!(
                questions = counts.questions,
                attempts = counts.attempts,
                card_states = counts.card_states,
                review_logs = counts.review_logs,
                session_questions = counts.session_questions,
                test_questions = counts.test_questions,
                "mock question cleanup completed"
            );
        }
        Ok(None) => {}
        Err(err) => {
            tracing::error!(error = %err, "mock question cleanup failed");
        }
    }
    match store.run_topic_study_flags_v1_if_needed().await {
        Ok(Some(updated)) => {
            tracing::info!(topics_updated = updated, "topic study-flag reclassification completed");
        }
        Ok(None) => {}
        Err(err) => {
            tracing::error!(error = %err, "topic study-flag reclassification failed");
        }
    }
}