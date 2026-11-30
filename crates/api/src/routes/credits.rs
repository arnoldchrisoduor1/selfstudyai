use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::Value;
use storage::CreditsRepository;
use study_core::{CreditKind, CreditsLedgerEntry, TopUpRequest};

use crate::audit;
use crate::auth_context::current_user;
use crate::error::ApiError;
use crate::flags;
use crate::phase5;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct AutoReloadBody {
    pub enabled: bool,
    pub threshold: Option<i64>,
    pub amount: Option<i64>,
}

pub async fn balance(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Value>, ApiError> {
    let user = current_user(&state, &headers).await?;
    let balance = state.store.balance(&user.user_id).await?;
    Ok(Json(phase5::decorate_balance(&state, &user.user_id, balance).await?))
}

pub async fn ledger(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Value>>, ApiError> {
    let user = current_user(&state, &headers).await?;
    let rows = state.store.list_ledger(&user.user_id, 100).await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(phase5::decorate_ledger_entry(&state, &row).await?);
    }
    Ok(Json(out))
}

pub async fn ledger_csv(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    if !flags::enabled(&state, "credits_plan").await {
        return Err(ApiError::NotFound);
    }
    let user = current_user(&state, &headers).await?;
    audit::record(&state, &headers, Some(user.user_id.clone()), "export", None).await;
    let body = phase5::ledger_csv_body(&state, &user.user_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
        body,
    )
        .into_response())
}

pub async fn auto_reload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AutoReloadBody>,
) -> Result<Json<Value>, ApiError> {
    if !flags::enabled(&state, "credits_plan").await {
        return Err(ApiError::NotFound);
    }
    let user = current_user(&state, &headers).await?;
    if body.enabled {
        return Err(ApiError::Invalid("auto-reload is off"));
    }
    state
        .store
        .set_credit_plan_auto_reload(
            &user.user_id,
            false,
            body.threshold,
            body.amount,
        )
        .await?;
    let balance = state.store.balance(&user.user_id).await?;
    Ok(Json(phase5::decorate_balance(&state, &user.user_id, balance).await?))
}

pub async fn topup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TopUpRequest>,
) -> Result<Json<CreditsLedgerEntry>, ApiError> {
    let user = current_user(&state, &headers).await?;
    if body.amount_credits <= 0 {
        return Err(ApiError::Invalid("amount must be positive"));
    }
    let payment = state
        .payment
        .start_topup(&user.user_id, body.amount_credits, &body.idempotency_key)
        .await
        .map_err(ApiError::InvalidOwned)?;
    let entry = state
        .store
        .append_entry(
            &user.user_id,
            payment.credits,
            CreditKind::Topup,
            Some(payment.reference),
        )
        .await?;
    audit::record(
        &state,
        &headers,
        Some(user.user_id.clone()),
        "credit_change",
        Some(entry.id.clone()),
    )
    .await;
    Ok(Json(entry))
}

pub async fn admin_adjust(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TopUpRequest>,
) -> Result<Json<CreditsLedgerEntry>, ApiError> {
    let user = current_user(&state, &headers).await?;
    if std::env::var("ADMIN_USER_ID")
        .map(|id| id == user.user_id)
        .unwrap_or(false)
    {
        return topup(State(state), headers, Json(body)).await;
    }
    Err(ApiError::Invalid("admin only"))
}

pub async fn ensure_cloud_spend(
    state: &AppState,
    user_id: &str,
    estimate: i64,
) -> Result<String, ApiError> {
    let day_start = Utc::now().date_naive().and_hms_opt(0, 0, 0).unwrap().to_string();
    let spent = state.store.spend_today(user_id, &day_start).await?;
    if spent + estimate > state.credits_daily_cap {
        return Err(ApiError::Invalid("daily spend cap reached"));
    }
    state
        .store
        .reserve(user_id, estimate)
        .await
        .map_err(|e| match e {
            storage::StorageError::Invalid("insufficient credits") => {
                ApiError::Invalid("insufficient credits")
            }
            other => other.into(),
        })
}