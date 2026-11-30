use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use storage::connect;
use tower::ServiceExt;

use api::{router, AppState};

async fn app() -> (axum::Router, storage::Store) {
    let store = connect("sqlite::memory:").await.expect("db");
    let state = AppState::new(store.clone(), "data/files".into(), 1024);
    (router(state, &[]), store)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn openapi_hidden_until_flag_on() {
    let (app, store) = app().await;
    let off = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(off.status(), StatusCode::NOT_FOUND);
    assert_eq!(json_body(off).await["error"], "not_found");

    store
        .set_install_flag("openapi_export", true)
        .await
        .expect("flag");
    let on = app
        .oneshot(
            Request::builder()
                .uri("/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(on.status(), StatusCode::OK);
    let spec = json_body(on).await;
    assert_eq!(spec["openapi"], "3.1.0");
    let paths = spec["paths"].as_object().expect("paths");
    for path in [
        "/healthz",
        "/openapi.json",
        "/subjects",
        "/subjects/{id}",
        "/settings",
        "/settings/{id}",
        "/local-profiles",
        "/local-profiles/{id}",
        "/flags",
    ] {
        assert!(paths.contains_key(path), "missing {path}");
    }
    assert!(paths["/subjects"]["get"].is_object());
    assert!(paths["/subjects"]["post"].is_object());
    assert!(spec["components"]["schemas"]["Page"].is_object());
    assert!(spec["components"]["schemas"]["ApiError"].is_object());
    let public_q = spec["components"]["schemas"]["QuestionPublic"].to_string();
    assert!(!public_q.contains("correct_option"));
    assert!(!public_q.contains("model_answer"));
    let registered = router_paths();
    let documented: std::collections::BTreeSet<String> = paths.keys().cloned().collect();
    assert_eq!(documented, registered);
    let sign_in = &spec["components"]["schemas"]["SignInResponse"];
    assert!(
        sign_in["oneOf"].is_array(),
        "sign-in response must be oneOf, got {sign_in}"
    );
    let text = spec.to_string();
    assert!(!text.contains("ip_hint"));
    assert!(!text.contains("sk-"));
    assert!(text.contains("idempotency_key"));
}

fn router_paths() -> std::collections::BTreeSet<String> {
    let src = include_str!("../src/routes/mod.rs");
    let mut set = std::collections::BTreeSet::new();
    let mut rest = src;
    while let Some(idx) = rest.find(".route(") {
        rest = &rest[idx + ".route(".len()..];
        let Some(start) = rest.find('"') else {
            break;
        };
        rest = &rest[start + 1..];
        let end = rest.find('"').expect("route string");
        set.insert(rest[..end].to_owned());
        rest = &rest[end..];
    }
    set
}

#[tokio::test]
async fn subjects_stay_a_json_array() {
    let (app, _) = app().await;
    let response = app
        .oneshot(
            Request::builder()
                .uri("/subjects")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(json_body(response).await.as_array().is_some());
}
