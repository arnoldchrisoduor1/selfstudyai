use axum::http::HeaderMap;

use crate::flags;
use crate::state::AppState;

pub fn client_ip(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get("x-forwarded-for")?.to_str().ok()?;
    let hop = raw.split(',').next()?.trim();
    if hop.is_empty() {
        return None;
    }
    Some(hop.chars().take(64).collect())
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Flag off and insert failure leave the original request successful.
pub async fn record(
    state: &AppState,
    headers: &HeaderMap,
    user_id: Option<String>,
    action: &str,
    target_id: Option<String>,
) {
    if !flags::enabled(state, "audit_log").await {
        return;
    }
    if let Err(err) = state
        .store
        .insert_audit(
            user_id,
            action,
            target_id,
            client_ip(headers),
            user_agent(headers),
        )
        .await
    {
        tracing::error!(action, error = %err, "audit insert failed");
    }
}
