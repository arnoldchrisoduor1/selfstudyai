use std::future::Future;

use axum::http::{HeaderMap, StatusCode};
use sha2::{Digest, Sha256};
use storage::{IdempotencyClaim, Store};

use crate::error::ApiError;

pub fn require_key(headers: &HeaderMap) -> Result<&str, ApiError> {
    let raw = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let Some(key) = raw else {
        return Err(ApiError::Invalid("idempotency key required"));
    };
    validate_key(key)?;
    Ok(key)
}

pub fn validate_key(key: &str) -> Result<(), ApiError> {
    let bytes = key.as_bytes();
    if bytes.is_empty() || bytes.len() > 200 || bytes.iter().any(|byte| !(0x21..=0x7e).contains(byte)) {
        return Err(ApiError::Invalid("idempotency key required"));
    }
    Ok(())
}

pub fn request_hash(method: &str, path: &str, body: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(method.as_bytes());
    hasher.update(b"\n");
    hasher.update(path.as_bytes());
    hasher.update(b"\n");
    hasher.update(body);
    hex::encode(hasher.finalize())
}

pub async fn execute<F, Fut>(
    store: &Store,
    method: &str,
    path: &str,
    key: &str,
    body: &[u8],
    run: F,
) -> Result<(StatusCode, Vec<u8>), ApiError>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<(StatusCode, Vec<u8>), ApiError>>,
{
    validate_key(key)?;
    let scope = Store::idempotency_scope();
    let hash = request_hash(method, path, body);
    match store.begin_idempotency(&scope, key, &hash).await? {
        IdempotencyClaim::HashConflict => Err(ApiError::Conflict),
        IdempotencyClaim::Replay {
            status_code,
            response_body,
        } => Ok((
            StatusCode::from_u16(u16::try_from(status_code).unwrap_or(500))
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            response_body.into_bytes(),
        )),
        IdempotencyClaim::Started => {
            let outcome = run().await;
            let (status, bytes, result) = match outcome {
                Ok((status, bytes)) => (status, bytes.clone(), Ok((status, bytes))),
                Err(err) => {
                    let (status, bytes) = error_body(&err);
                    (status, bytes, Err(err))
                }
            };
            store
                .finish_idempotency(&scope, key, status.as_u16() as i64, &String::from_utf8_lossy(&bytes))
                .await?;
            result
        }
    }
}

fn error_body(err: &ApiError) -> (StatusCode, Vec<u8>) {
    let (status, value) = match err {
        ApiError::NotFound => (StatusCode::NOT_FOUND, serde_json::json!({ "error": "not_found" })),
        ApiError::Unauthorized => (
            StatusCode::UNAUTHORIZED,
            serde_json::json!({ "error": "unauthorized" }),
        ),
        ApiError::Invalid(message) => (
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "invalid", "message": message }),
        ),
        ApiError::InvalidOwned(message) => (
            StatusCode::BAD_REQUEST,
            serde_json::json!({ "error": "invalid", "message": message }),
        ),
        ApiError::PayloadTooLarge(message) => (
            StatusCode::PAYLOAD_TOO_LARGE,
            serde_json::json!({ "error": "file_too_large", "message": message }),
        ),
        ApiError::Conflict => (StatusCode::CONFLICT, serde_json::json!({ "error": "conflict" })),
        ApiError::PaymentRequired(message) => (
            StatusCode::PAYMENT_REQUIRED,
            serde_json::json!({ "error": "credit_blocked", "message": message }),
        ),
        ApiError::Storage(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            serde_json::json!({ "error": "storage_error" }),
        ),
        ApiError::Upstream(message) => (
            StatusCode::BAD_GATEWAY,
            serde_json::json!({ "error": "upstream_error", "message": message }),
        ),
    };
    (status, value.to_string().into_bytes())
}
