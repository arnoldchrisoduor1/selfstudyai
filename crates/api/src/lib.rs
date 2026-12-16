pub mod cleanup;
pub mod config;
mod auth_context;
mod auth_util;
mod email;
pub mod error;
pub mod flags;
pub mod idempotency;
mod jobs;
mod outbox;
pub mod openapi;
mod openapi_paths;
mod openapi_schemas;
mod audit;
mod middleware;
pub mod page;
mod payment;
mod rate_limit;
mod routes;
pub mod learning_services;
pub mod seed;
pub mod services;
mod source_pages;
mod state;
mod tenant_scope;
mod url_fetch;
pub mod review_load;
pub mod phase3;
pub mod phase4;
pub mod phase5;
pub mod tutor_flow;
pub mod tutor_lessons;
pub mod experience;

use axum::extract::{DefaultBodyLimit, Request};
use axum::middleware::{from_fn, Next};
use axum::Router;
use http::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, COOKIE};
use http::{HeaderName, HeaderValue, Method};
use storage::Repository;
use tower_http::cors::CorsLayer;

pub use email::ConsoleSender;
pub use outbox::sweep;
pub use state::AppState;

use crate::middleware::access_log::log_request;
use crate::middleware::request_id::attach_request_id;

pub fn router(state: AppState, cors_origins: &[String]) -> Router {
    // Axum defaults to 2 MiB. Raise to MAX_UPLOAD_BYTES (+ multipart overhead) so
    // large PDFs reach the handler instead of getting a connection reset.
    let body_limit = state
        .max_upload_bytes
        .saturating_add(1024 * 1024)
        .max(2 * 1024 * 1024);
    // Session is read on every request and stored as the tenant, including
    // routes that forget to call with_data_tenant. Added first so it sits
    // inside the log and CORS layers.
    let tenant_state = state.clone();
    let mut app = routes::routes()
        .layer(DefaultBodyLimit::max(body_limit))
        .with_state(state);
    app = app.layer(from_fn(move |req: Request, next: Next| {
        let state = tenant_state.clone();
        async move {
            let user_id = crate::auth_context::optional_user(&state, req.headers())
                .await
                .map(|user| user.user_id);
            storage::with_tenant_user(user_id, next.run(req)).await
        }
    }));
    app = app.layer(from_fn(log_request));
    app = app.layer(from_fn(attach_request_id));
    if let Some(cors) = cors_layer(cors_origins) {
        app = app.layer(cors);
    }
    app
}

fn cors_layer(origins: &[String]) -> Option<CorsLayer> {
    let mut parsed = Vec::new();
    for origin in origins {
        match origin.parse::<HeaderValue>() {
            Ok(value) => parsed.push(value),
            Err(_) => tracing::warn!(origin, "cors origin skipped"),
        }
    }
    if parsed.is_empty() {
        return None;
    }
    Some(
        CorsLayer::new()
            .allow_origin(parsed)
            .allow_credentials(true)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                CONTENT_TYPE,
                ACCEPT,
                AUTHORIZATION,
                COOKIE,
                HeaderName::from_static("idempotency-key"),
            ]),
    )
}

pub fn log_dependencies(state: &AppState) {
    tracing::info!(
        domain = "study_core",
        backend = state.store.backend(),
        ingest = ingest::IngestPipeline::status(),
        "dependencies ready"
    );
}
