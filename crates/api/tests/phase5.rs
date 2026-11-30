use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use learning::calculate_points;
use serde_json::{json, Value};
use storage::{
    AttemptRepository, FinalTestRepository, LearningSettingsRepository, NewAttemptRow,
    NewFinalTestRow, NewPointsLedgerRow, NewReviewLogRow, PointsLedgerRepository,
    QuestionRepository, ReviewLogRepository, SourceRepository, StudySessionRepository,
    SubjectRepository,
};
use study_core::{CognitiveLevel, FakeClock, NewQuestion, NewSource, QuestionKind, StudyMode};
use tower::ServiceExt;

async fn app() -> (axum::Router, api::AppState, Arc<FakeClock>) {
    let start = DateTime::parse_from_rfc3339("2026-11-21T20:30:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let fake = Arc::new(FakeClock::new(start));
    let store = storage::connect_with_clock(
        "sqlite::memory:",
        fake.clone() as Arc<dyn study_core::Clock>,
    )
    .await
    .expect("db");
    let state = api::AppState::with_scheduler(
        store,
        std::env::temp_dir(),
        64,
        Arc::new(learning::FsrsScheduler),
        Some(fake.clone()),
    );
    (api::router(state.clone(), &[]), state, fake)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

async fn send(app: &axum::Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    (status, json_body(response).await)
}

fn empty_scope() -> study_core::SessionScope {
    study_core::SessionScope {
        topic_ids: vec![],
        source_ids: vec![],
        question_ids: vec![],
    }
}

fn mcq(subject_id: &str) -> NewQuestion {
    NewQuestion {
        subject_id: subject_id.to_owned(),
        source_id: None,
        topic_id: None,
        kind: QuestionKind::Mcq.as_str().into(),
        cognitive_level: CognitiveLevel::Recall.as_str().into(),
        stem: "stem".into(),
        options: Some(json!(["a", "b"])),
        correct_option: Some("a".into()),
        model_answer: None,
        explanation: None,
        grounding: "notes".into(),
        citations: json!({"type":"notes","chunk_ids":["chunk-test-1"]}),
        is_gold: false,
        gold_status: "none".into(),
        status: "active".into(),
        generated_by: None,
        prompt_version: None,
    }
}

#[tokio::test]
async fn reporting_window_flag_and_patch() {
    let (app, state, _) = app().await;
    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/analytics/window")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state
        .store
        .set_install_flag("reporting_window", true)
        .await
        .unwrap();
    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/learning-settings")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["settings"]["semester_start"].is_null());

    let (status, _) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri("/learning-settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({"semester_start": "not-a-date"}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri("/learning-settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({"semester_start": "2026-09-01"}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/analytics/window")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["semester_start"], "2026-09-01");
    assert_eq!(body["from"], "2026-09-01");
    assert_eq!(body["to"], "2026-11-21");
}

#[tokio::test]
async fn study_time_reviews_peak_and_ingest() {
    let (app, state, _) = app().await;
    state
        .store
        .set_install_flag("study_time", true)
        .await
        .unwrap();
    LearningSettingsRepository::update_user_patch(
        &state.store,
        study_core::LearningSettingsPatch {
            timezone: Some("UTC".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let subject = SubjectRepository::create_subject(
        &state.store,
        study_core::NewSubject {
            name: "Alg".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        },
    )
    .await
    .unwrap();
    let question = QuestionRepository::create_question(&state.store, mcq(&subject.id))
        .await
        .unwrap();
    let session = StudySessionRepository::create_session(
        &state.store,
        study_core::NewStudySession {
            subject_id: subject.id.clone(),
            scope: empty_scope(),
            grounding_mode: "notes".into(),
            burst_size: Some(1),
            mode: Some(StudyMode::ReviewDue.as_str().into()),
        },
        1,
    )
    .await
    .unwrap();
    for _ in 0..2 {
        let attempt = AttemptRepository::create_attempt(
            &state.store,
            NewAttemptRow {
                question_id: question.id.clone(),
                session_id: Some(session.id.clone()),
                test_id: None,
                answer_text: None,
                selected_option: Some("a".into()),
                score: 1.0,
                verdict: "correct".into(),
                feedback: json!({}),
                graded_by: "exact".into(),
                confidence: None,
                time_taken_ms: None,
            },
        )
        .await
        .unwrap();
        ReviewLogRepository::create(
            &state.store,
            NewReviewLogRow {
                question_id: question.id.clone(),
                attempt_id: attempt.id,
                rating: "good".into(),
                state_before: "new".into(),
                state_after: "learning".into(),
                scheduled_days: 1.0,
                elapsed_days: 0.0,
            },
        )
        .await
        .unwrap();
    }
    let _ = SourceRepository::create_source(
        &state.store,
        NewSource {
            subject_id: subject.id.clone(),
            title: "Notes".into(),
            kind: "notes".into(),
            file_name: "notes.md".into(),
            content_hash: "hash-phase5".into(),
        },
    )
    .await
    .unwrap();

    let logs = state.store.review_logs_with_subject().await.unwrap();
    assert_eq!(logs.len(), 2);

    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/analytics/study-time?from=2026-11-21&to=2026-11-21")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["by_modality"]["review"], 1);
    assert_eq!(body["by_modality"]["ingest"], 1);
    // Two review logs (0.5 each) plus ingest stand-in (1) share FakeClock hour 20.
    assert_eq!(body["by_hour"][20], 2);
    assert_eq!(body["peak"]["start_hour"], 19);
}

#[tokio::test]
async fn points_breakdown_splits_quiz_and_skips_tests() {
    let (app, state, _) = app().await;
    state
        .store
        .set_install_flag("points_breakdown", true)
        .await
        .unwrap();
    LearningSettingsRepository::update_user_patch(
        &state.store,
        study_core::LearningSettingsPatch {
            timezone: Some("UTC".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let subject = SubjectRepository::create_subject(
        &state.store,
        study_core::NewSubject {
            name: "Pts".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        },
    )
    .await
    .unwrap();
    let question = QuestionRepository::create_question(&state.store, mcq(&subject.id))
        .await
        .unwrap();
    let session = StudySessionRepository::create_session(
        &state.store,
        study_core::NewStudySession {
            subject_id: subject.id.clone(),
            scope: empty_scope(),
            grounding_mode: "notes".into(),
            burst_size: Some(1),
            mode: Some(StudyMode::Practice.as_str().into()),
        },
        1,
    )
    .await
    .unwrap();
    StudySessionRepository::end_session(&state.store, &session.id)
        .await
        .unwrap();
    let attempt = AttemptRepository::create_attempt(
        &state.store,
        NewAttemptRow {
            question_id: question.id.clone(),
            session_id: Some(session.id.clone()),
            test_id: None,
            answer_text: None,
            selected_option: Some("a".into()),
            score: 1.0,
            verdict: "correct".into(),
            feedback: json!({}),
            graded_by: "exact".into(),
            confidence: None,
            time_taken_ms: None,
        },
    )
    .await
    .unwrap();
    let breakdown = calculate_points(learning::PointsInput {
        kind: QuestionKind::Mcq,
        level: CognitiveLevel::Recall,
        score: 1.0,
        is_gold: false,
        streak_days: 0,
        in_test: false,
        already_answered_today: false,
        integrity_earns_bonus: true,
        config: &study_core::PointsConfig::default(),
    });
    PointsLedgerRepository::append(
        &state.store,
        NewPointsLedgerRow {
            amount: breakdown.total,
            reason: "answer".into(),
            attempt_id: Some(attempt.id.clone()),
            test_id: None,
            multiplier_breakdown: serde_json::to_value(&breakdown).unwrap(),
        },
    )
    .await
    .unwrap();
    PointsLedgerRepository::append(
        &state.store,
        NewPointsLedgerRow {
            amount: 5,
            reason: "answer".into(),
            attempt_id: Some("missing".into()),
            test_id: Some("test-x".into()),
            multiplier_breakdown: json!({}),
        },
    )
    .await
    .unwrap();

    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/points/breakdown?from=2026-11-21&to=2026-11-21")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["quizzes"].as_i64().unwrap() > 0);
    assert_eq!(
        body["reviews"].as_i64().unwrap()
            + body["quizzes"].as_i64().unwrap()
            + body["gold"].as_i64().unwrap()
            + body["streak"].as_i64().unwrap(),
        body["total"].as_i64().unwrap()
    );
}

#[tokio::test]
async fn activity_feed_groups_reviews() {
    let (app, state, _) = app().await;
    state
        .store
        .set_install_flag("activity_feed", true)
        .await
        .unwrap();
    let subject = SubjectRepository::create_subject(
        &state.store,
        study_core::NewSubject {
            name: "Feed".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        },
    )
    .await
    .unwrap();
    let question = QuestionRepository::create_question(&state.store, mcq(&subject.id))
        .await
        .unwrap();
    let session = StudySessionRepository::create_session(
        &state.store,
        study_core::NewStudySession {
            subject_id: subject.id.clone(),
            scope: empty_scope(),
            grounding_mode: "notes".into(),
            burst_size: Some(1),
            mode: Some(StudyMode::ReviewDue.as_str().into()),
        },
        1,
    )
    .await
    .unwrap();
    for _ in 0..3 {
        let attempt = AttemptRepository::create_attempt(
            &state.store,
            NewAttemptRow {
                question_id: question.id.clone(),
                session_id: Some(session.id.clone()),
                test_id: None,
                answer_text: None,
                selected_option: Some("a".into()),
                score: 1.0,
                verdict: "correct".into(),
                feedback: json!({}),
                graded_by: "exact".into(),
                confidence: None,
                time_taken_ms: None,
            },
        )
        .await
        .unwrap();
        ReviewLogRepository::create(
            &state.store,
            NewReviewLogRow {
                question_id: question.id.clone(),
                attempt_id: attempt.id,
                rating: "good".into(),
                state_before: "new".into(),
                state_after: "learning".into(),
                scheduled_days: 1.0,
                elapsed_days: 0.0,
            },
        )
        .await
        .unwrap();
    }

    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/activity?limit=50")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let reviews: Vec<_> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["kind"] == "review")
        .collect();
    assert_eq!(reviews.len(), 1);
    assert_eq!(reviews[0]["detail"], "3");
}

#[tokio::test]
async fn analytics_export_includes_test_without_ip() {
    let (app, state, _) = app().await;
    state
        .store
        .set_install_flag("analytics_export", true)
        .await
        .unwrap();
    LearningSettingsRepository::update_user_patch(
        &state.store,
        study_core::LearningSettingsPatch {
            timezone: Some("UTC".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let subject = SubjectRepository::create_subject(
        &state.store,
        study_core::NewSubject {
            name: "Export".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        },
    )
    .await
    .unwrap();
    let test = FinalTestRepository::create(
        &state.store,
        NewFinalTestRow {
            subject_id: subject.id,
            config: json!({}),
            time_limit_s: None,
        },
    )
    .await
    .unwrap();
    FinalTestRepository::submit_test(&state.store, &test.id, 0.8, true)
        .await
        .unwrap();

    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/exports/analytics?from=2026-11-01&to=2026-11-30")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.get("ip").is_none());
    assert!(body["retention"]["retention"].is_null());
    assert!(body["tests"].as_array().unwrap().iter().any(|row| row["id"] == test.id));
}