use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use api::{router, AppState};

async fn app() -> (axum::Router, storage::Store) {
    let store = storage::connect("sqlite::memory:").await.expect("db");
    let state = AppState::new(store.clone(), "data/files".into(), 1024);
    (router(state, &[]), store)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

async fn sign_up(app: &axum::Router, email: &str) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/sign-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "email": email, "password": "password-long-enough" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

fn sign_in(email: &str, forwarded: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/auth/sign-in")
        .header("content-type", "application/json");
    if let Some(value) = forwarded {
        builder = builder.header("x-forwarded-for", value);
    }
    builder
        .body(Body::from(
            json!({ "email": email, "password": "password-long-enough" }).to_string(),
        ))
        .unwrap()
}

#[tokio::test]
async fn audit_off_writes_nothing() {
    let (app, store) = app().await;
    sign_up(&app, "off@example.com").await;
    let response = app.oneshot(sign_in("off@example.com", None)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(store.list_audit().await.unwrap().is_empty());
}

#[tokio::test]
async fn audit_on_records_sign_in_and_skips_failure() {
    let (app, store) = app().await;
    store.set_install_flag("audit_log", true).await.unwrap();
    sign_up(&app, "on@example.com").await;
    let bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/sign-in")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "email": "on@example.com", "password": "wrong-password-value" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    assert!(store.list_audit().await.unwrap().is_empty());

    let ok = app
        .clone()
        .oneshot(sign_in(
            "on@example.com",
            Some("203.0.113.5, 10.0.0.1"),
        ))
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let cookie = ok
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let body = json_body(ok).await;
    assert!(body.get("ip").is_none());
    assert!(body["session"].get("ip_hint").is_none());
    let rows = store.list_audit().await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, "sign_in");
    assert!(rows[0].1.is_some());
    assert_eq!(rows[0].2.as_deref(), Some("203.0.113.5"));

    let me = app
        .oneshot(
            Request::builder()
                .uri("/auth/me")
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me.status(), StatusCode::OK);
    let me_body = json_body(me).await;
    let sessions = me_body["sessions"].as_array().unwrap();
    assert!(!sessions.is_empty());
    assert!(sessions.iter().all(|session| session.get("ip_hint").is_none()));
}

#[tokio::test]
async fn signed_out_export_audits_null_user() {
    let (app, store) = app().await;
    store.set_install_flag("audit_log", true).await.unwrap();
    let response = app
        .oneshot(
            Request::builder()
                .uri("/export")
                .header("x-forwarded-for", &"x".repeat(80))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert!(body.get("ip").is_none());
    let rows = store.list_audit().await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, "export");
    assert!(rows[0].1.is_none());
    assert_eq!(rows[0].2.as_ref().map(|ip| ip.chars().count()), Some(64));
}
