use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use storage::connect;
use tower::ServiceExt;

use api::idempotency::execute;
use api::{flags, router, AppState};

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
    let body = json_body(response).await;
    assert!(body.as_array().is_some());
}

#[tokio::test]
async fn idempotency_replays_and_conflicts() {
    let store = connect("sqlite::memory:").await.expect("db");
    let runs = Arc::new(AtomicU32::new(0));
    let first = execute(&store, "POST", "/paid", "key-1", b"{\"a\":1}", {
        let runs = runs.clone();
        move || {
            let runs = runs.clone();
            async move {
                runs.fetch_add(1, Ordering::SeqCst);
                Ok((StatusCode::CREATED, br#"{"ok":true}"#.to_vec()))
            }
        }
    })
    .await
    .unwrap();
    let second = execute(&store, "POST", "/paid", "key-1", b"{\"a\":1}", {
        let runs = runs.clone();
        move || {
            let runs = runs.clone();
            async move {
                runs.fetch_add(1, Ordering::SeqCst);
                Ok((StatusCode::CREATED, br#"{"ok":true}"#.to_vec()))
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    assert_eq!(first, second);
    assert_eq!(first.0, StatusCode::CREATED);

    let conflict_runs = Arc::new(AtomicU32::new(0));
    let conflict = execute(&store, "POST", "/paid", "key-1", b"{\"a\":2}", {
        let conflict_runs = conflict_runs.clone();
        move || {
            let conflict_runs = conflict_runs.clone();
            async move {
                conflict_runs.fetch_add(1, Ordering::SeqCst);
                Ok((StatusCode::CREATED, b"{}".to_vec()))
            }
        }
    })
    .await;
    assert_eq!(conflict_runs.load(Ordering::SeqCst), 0);
    match conflict {
        Err(err) => {
            let response = axum::response::IntoResponse::into_response(err);
            assert_eq!(response.status(), StatusCode::CONFLICT);
        }
        Ok(_) => panic!("expected conflict"),
    }
}

#[tokio::test]
async fn flags_install_and_user_override() {
    let (app, store) = app().await;
    let fresh = app
        .clone()
        .oneshot(Request::builder().uri("/flags").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(fresh.status(), StatusCode::OK);
    let body = json_body(fresh).await;
    for name in [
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
    ] {
        assert_eq!(body["flags"][name], false, "{name}");
    }
    assert_eq!(body["flags"].as_object().unwrap().len(), 32);

    store.set_install_flag("jobs", true).await.unwrap();
    let state = AppState::new(store.clone(), "data/files".into(), 1024);
    assert!(flags::enabled(&state, "jobs").await);
    assert!(!flags::enabled(&state, "not-a-flag").await);

    let signed_out = app
        .clone()
        .oneshot(Request::builder().uri("/flags").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let signed_out = json_body(signed_out).await;
    assert_eq!(signed_out["flags"]["jobs"], true);

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/sign-up")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"email":"flags@example.com","password":"password-long-enough"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::OK);
    let user = json_body(created).await;
    let user_id = user["id"].as_str().unwrap();
    store
        .set_flag_override(user_id, "jobs", false)
        .await
        .unwrap();

    let signed_in = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/auth/sign-in")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"email":"flags@example.com","password":"password-long-enough"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(signed_in.status(), StatusCode::OK);
    let cookie = signed_in
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();

    let overridden = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/flags")
                .header("cookie", cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let overridden = json_body(overridden).await;
    assert_eq!(overridden["flags"]["jobs"], false);

    let still_install = app
        .oneshot(Request::builder().uri("/flags").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let still_install = json_body(still_install).await;
    assert_eq!(still_install["flags"]["jobs"], true);
}
