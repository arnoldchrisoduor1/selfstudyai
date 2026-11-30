use crate::flags;
use crate::state::AppState;

/// Flag off skips the insert. A failed insert or a failed mark leaves the domain write intact.
pub async fn emit(state: &AppState, event_type: &str, payload: serde_json::Value) {
    if !flags::enabled(state, "outbox").await {
        return;
    }
    let user_id = storage::tenant_user_id();
    let payload_text = payload.to_string();
    let id = match state
        .store
        .insert_outbox(user_id, event_type, &payload_text)
        .await
    {
        Ok(id) => id,
        Err(err) => {
            tracing::error!(event_type, error = %err, "outbox insert failed");
            return;
        }
    };
    let store = state.store.clone();
    tokio::spawn(async move {
        if let Err(err) = store.mark_outbox_delivered(&id).await {
            tracing::error!(error = %err, "outbox mark failed");
        }
    });
}

pub async fn sweep(store: &storage::Store) {
    if let Err(err) = store.sweep_outbox().await {
        tracing::error!(error = %err, "outbox sweep failed");
    }
}
