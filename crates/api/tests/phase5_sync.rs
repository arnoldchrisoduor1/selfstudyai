use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Duration, Utc};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use study_core::{Clock, FakeClock};
use tower::ServiceExt;

use api::{router, AppState};

async fn app_with_clock() -> (axum::Router, storage::Store, Arc<FakeClock>) {
    let start = DateTime::parse_from_rfc3339("2026-11-21T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let fake = Arc::new(FakeClock::new(start));
    let store =
        storage::connect_with_clock("sqlite::memory:", fake.clone() as Arc<dyn study_core::Clock>)
            .await
            .expect("db");
    let state = AppState::new(store.clone(), "data/files".into(), 1024);
    let app = router(state, &["http://localhost:3000".into()]);
    (app, store, fake)
}

async fn response_json(res: axum::response::Response) -> Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn sign_up(app: &axum::Router, email: &str) -> String {
    let sign_up = Request::builder()
        .method("POST")
        .uri("/auth/sign-up")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "email": email, "password": "password-long-enough" }).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(sign_up).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = response_json(res).await;
    body["id"]
        .as_str()
        .unwrap_or_else(|| panic!("sign-up body={body}"))
        .to_owned()
}

async fn sign_in_cookie(app: &axum::Router, email: &str) -> String {
    let sign_in = Request::builder()
        .method("POST")
        .uri("/auth/sign-in")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "email": email, "password": "password-long-enough" }).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(sign_in).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.headers()
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .expect("session cookie")
        .to_string()
}

async fn sync_status(app: &axum::Router, cookie: Option<&str>) -> Value {
    let mut builder = Request::builder().method("GET").uri("/sync/status");
    if let Some(value) = cookie {
        builder = builder.header("cookie", value);
    }
    let res = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    response_json(res).await
}

async fn sync_push(app: &axum::Router, cookie: &str, device_id: &str) {
    let push = Request::builder()
        .method("POST")
        .uri("/sync/push")
        .header("content-type", "application/json")
        .header("cookie", cookie)
        .body(Body::from(
            json!({ "device_id": device_id, "records": [] }).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(push).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn sync_status_flag_off_omits_devices() {
    let (app, store, _fake) = app_with_clock().await;
    let user_id = sign_up(&app, "off@example.com").await;
    let cookie = sign_in_cookie(&app, "off@example.com").await;
    let body = sync_status(&app, Some(&cookie)).await;
    assert!(body.get("devices").is_none());
    assert!(body.get("encrypted").is_none());
    assert!(body["last_sync_at"].is_null());
    sync_push(&app, &cookie, "device-a").await;
    let rows = store.list_sync_cursors(&user_id).await.unwrap();
    assert!(rows.is_empty());
}

#[tokio::test]
async fn sync_status_flag_on_signed_out() {
    let (app, store, _fake) = app_with_clock().await;
    store.set_install_flag("sync_status", true).await.unwrap();
    let body = sync_status(&app, None).await;
    assert_eq!(body["state"], "offline");
    assert_eq!(body["message"], "sign in to sync");
    assert_eq!(body["encrypted"], false);
    assert_eq!(body["devices"], json!([]));
}

#[tokio::test]
async fn sync_push_writes_cursor_and_status_lists_devices() {
    let (app, store, fake) = app_with_clock().await;
    store.set_install_flag("sync_status", true).await.unwrap();
    let user_id = sign_up(&app, "sync1@example.com").await;
    let cookie = sign_in_cookie(&app, "sync1@example.com").await;
    let device = "9b1c0a3e-7e2d-4f1a-9c0b-6d5e4f3a2b1c";
    sync_push(&app, &cookie, device).await;
    let body = sync_status(&app, Some(&cookie)).await;
    assert_eq!(body["last_sync_at"], fake.now_rfc3339());
    assert_eq!(body["devices"].as_array().unwrap().len(), 1);
    assert_eq!(body["devices"][0]["device_id"], device);
    assert!(!body.as_object().unwrap().contains_key("cursor"));
    assert!(!body.as_object().unwrap().contains_key("ip"));
    let rows = store.list_sync_cursors(&user_id).await.unwrap();
    assert_eq!(rows.len(), 1);
}

#[tokio::test]
async fn sync_two_devices_and_isolation() {
    let (app, store, fake) = app_with_clock().await;
    store.set_install_flag("sync_status", true).await.unwrap();
    let user_a = sign_up(&app, "alice-sync@example.com").await;
    let cookie_a = sign_in_cookie(&app, "alice-sync@example.com").await;
    let _user_b = sign_up(&app, "bob-sync@example.com").await;
    let cookie_b = sign_in_cookie(&app, "bob-sync@example.com").await;

    sync_push(&app, &cookie_a, "device-one").await;
    fake.advance(Duration::seconds(60));
    sync_push(&app, &cookie_a, "device-two").await;
    let body_a = sync_status(&app, Some(&cookie_a)).await;
    assert_eq!(body_a["devices"].as_array().unwrap().len(), 2);
    assert_eq!(body_a["last_sync_at"], fake.now_rfc3339());

    sync_push(&app, &cookie_b, "bob-device").await;
    let body_b = sync_status(&app, Some(&cookie_b)).await;
    assert_eq!(body_b["devices"][0]["device_id"], "bob-device");
    let rows_a = store.list_sync_cursors(&user_a).await.unwrap();
    assert_eq!(rows_a.len(), 2);
    assert!(rows_a.iter().all(|row| row.device_id != "bob-device"));
}

#[tokio::test]
async fn sync_push_empty_device_id_skips_cursor() {
    let (app, store, _fake) = app_with_clock().await;
    store.set_install_flag("sync_status", true).await.unwrap();
    let user_id = sign_up(&app, "empty-dev@example.com").await;
    let cookie = sign_in_cookie(&app, "empty-dev@example.com").await;
    sync_push(&app, &cookie, "").await;
    assert!(store.list_sync_cursors(&user_id).await.unwrap().is_empty());
}