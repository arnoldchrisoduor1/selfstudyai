use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use storage::{
    AiProviderRepository, AttemptRepository, NewAiProvider, NewAttemptRow, NewChunkRow,
    NewTopicRow, QuestionRepository, SourceRepository, StudySessionRepository, SubjectRepository,
};
use study_core::{FakeClock, NewQuestion, NewSource, QuestionKind};
use tower::ServiceExt;

async fn app() -> (axum::Router, api::AppState, Arc<FakeClock>) {
    let start = DateTime::parse_from_rfc3339("2026-11-21T12:00:00Z")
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
    let router = api::router(state.clone(), &[]);
    (router, state, fake)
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

fn mcq(subject_id: &str, stem: &str) -> NewQuestion {
    NewQuestion {
        subject_id: subject_id.to_owned(),
        source_id: None,
        topic_id: None,
        kind: QuestionKind::Mcq.as_str().to_owned(),
        cognitive_level: "recall".into(),
        stem: stem.into(),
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

fn written(subject_id: &str, stem: &str) -> NewQuestion {
    let mut q = mcq(subject_id, stem);
    q.kind = QuestionKind::Written.as_str().to_owned();
    q.options = None;
    q.correct_option = None;
    q.model_answer = Some("answer".into());
    q
}

#[tokio::test]
async fn inference_mode_flag_off_404() {
    let (app, _, _) = app().await;
    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/inference-mode")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn inference_mode_get_put_template() {
    let (app, state, _) = app().await;
    state
        .store
        .set_install_flag("inference_mode", true)
        .await
        .unwrap();
    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/inference-mode")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["mode"], "template");
    assert!(body["provider_id"].is_null());

    let (status, body) = send(
        &app,
        Request::builder()
            .method("PUT")
            .uri("/inference-mode")
            .header("content-type", "application/json")
            .body(Body::from(json!({"mode":"template","provider_id":null}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["mode"], "template");
}

#[tokio::test]
async fn quiz_session_progress_and_kinds() {
    let (app, state, _) = app().await;
    state
        .store
        .set_install_flag("quiz_sessions", true)
        .await
        .unwrap();
    state
        .store
        .create_provider(NewAiProvider {
            name: "Mock".into(),
            kind: "mock".into(),
            base_url: None,
            api_key: None,
            chat_model: "mock-chat".into(),
            embedding_model: "mock-embed".into(),
            embedding_dimensions: 32,
        })
        .await
        .unwrap();
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Quiz".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let source = state
        .store
        .create_source(NewSource {
            subject_id: subject.id.clone(),
            title: "Quiz notes".into(),
            kind: "notes".into(),
            file_name: "quiz.md".into(),
            content_hash: "quiz-notes".into(),
        })
        .await
        .unwrap();
    state
        .store
        .replace_source_content(
            &source.id,
            &[NewTopicRow {
                title: "Recall".into(),
                parent_temp_index: None,
                position: 0,
                is_core: true,
                role: study_core::TopicRole::Core,
                include_in_study: true,
            }],
            &[NewChunkRow {
                topic_temp_index: 0,
                position: 0,
                text: "Active recall asks for the answer before showing it.".into(),
                token_count: 10,
                page_ref: None,
            }],
        )
        .await
        .unwrap();
    let a = state
        .store
        .create_question(mcq(&subject.id, "m1"))
        .await
        .unwrap();
    let _b = state
        .store
        .create_question(written(&subject.id, "w1"))
        .await
        .unwrap();
    let _c = state
        .store
        .create_question(mcq(&subject.id, "m2"))
        .await
        .unwrap();

    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject.id,
                    "scope": {"source_ids": [], "topic_ids": [], "question_ids": []},
                    "grounding_mode": "notes",
                    "burst_size": 2,
                    "kinds": {"mcq": false, "written": false}
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject.id,
                    "scope": {"source_ids": [], "topic_ids": [], "question_ids": []},
                    "grounding_mode": "notes",
                    "burst_size": 2,
                    "kinds": {"mcq": true, "written": false},
                    "application_pct": 20,
                    "estimated_minutes": 12,
                    "weak_only": false
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(session["answered_count"], 0);
    assert_eq!(session["quiz_length"], 2);
    assert_eq!(session["kinds"]["mcq"], true);
    assert_eq!(session["kinds"]["written"], false);
    assert_eq!(session["application_pct"], 20);
    assert_eq!(session["estimated_minutes"], 12);

    let (status, burst) = send(
        &app,
        Request::builder()
            .uri(format!("/sessions/{}/burst", session["id"].as_str().unwrap()))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let questions = burst["questions"].as_array().unwrap();
    assert!(!questions.is_empty());
    for question in questions {
        assert_eq!(question["kind"], "mcq");
    }

    state
        .store
        .create_attempt(NewAttemptRow {
            question_id: a.id.clone(),
            session_id: Some(session["id"].as_str().unwrap().to_owned()),
            test_id: None,
            answer_text: None,
            selected_option: Some("a".into()),
            score: 1.0,
            verdict: "correct".into(),
            feedback: json!({}),
            graded_by: "exact".into(),
            confidence: None,
            time_taken_ms: None,
        })
        .await
        .unwrap();

    let (status, got) = send(
        &app,
        Request::builder()
            .uri(format!("/sessions/{}", session["id"].as_str().unwrap()))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(got["answered_count"], 1);
}

#[tokio::test]
async fn quiz_history_retake_recommendation() {
    let (app, state, _) = app().await;
    state
        .store
        .set_install_flag("quiz_sessions", true)
        .await
        .unwrap();
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Hist".into(),
            description: None,
            category: Some("computer_science".into()),
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let q = state
        .store
        .create_question(mcq(&subject.id, "q1"))
        .await
        .unwrap();
    let created = state
        .store
        .create_session(
            study_core::NewStudySession {
                subject_id: subject.id.clone(),
                scope: study_core::SessionScope {
                    source_ids: vec![],
                    topic_ids: vec![],
                    question_ids: vec![],
                },
                grounding_mode: "notes".into(),
                burst_size: Some(1),
                mode: Some("practice".into()),
            },
            1,
        )
        .await
        .unwrap();
    state
        .store
        .update_session_scope(
            &created.id,
            json!({
                "source_ids": [],
                "topic_ids": [],
                "question_ids": [],
                "kinds": {"mcq": true, "written": true}
            }),
        )
        .await
        .unwrap();
    state
        .store
        .create_attempt(NewAttemptRow {
            question_id: q.id,
            session_id: Some(created.id.clone()),
            test_id: None,
            answer_text: None,
            selected_option: Some("a".into()),
            score: 0.8,
            verdict: "correct".into(),
            feedback: json!({}),
            graded_by: "exact".into(),
            confidence: None,
            time_taken_ms: None,
        })
        .await
        .unwrap();
    state.store.end_session(&created.id).await.unwrap();

    let (status, page) = send(
        &app,
        Request::builder()
            .uri(format!(
                "/sessions?status=finished&subject_id={}&pass=true",
                subject.id
            ))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["items"][0]["passed"], true);
    assert!((page["items"][0]["score"].as_f64().unwrap() - 0.8).abs() < 1e-5);

    let (status, retake) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/sessions/{}/retake", created.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_ne!(retake["id"], created.id);
    assert_eq!(retake["kinds"]["mcq"], true);

    let (status, rec) = send(
        &app,
        Request::builder()
            .uri(format!("/sessions/recommendation?subject_id={}", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rec["subject_id"], subject.id);
    assert!((rec["last_score"].as_f64().unwrap() - 0.8).abs() < 1e-5);
}

#[tokio::test]
async fn streak_milestones_on_dashboard() {
    let (app, state, _) = app().await;
    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/dashboard")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["streak"].get("next_days").is_none());

    state
        .store
        .set_install_flag("streak_milestones", true)
        .await
        .unwrap();
    let (status, body) = send(
        &app,
        Request::builder()
            .uri("/dashboard")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["streak"]["next_days"], 7);
    assert_eq!(body["streak"]["next_label"], "7 days");
}

#[tokio::test]
async fn cited_answers_template() {
    let (app, state, _) = app().await;
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/search/answer")
            .header("content-type", "application/json")
            .body(Body::from(json!({"question":"quorum"}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state
        .store
        .set_install_flag("cited_answers", true)
        .await
        .unwrap();
    state
        .store
        .set_install_flag("inference_mode", true)
        .await
        .unwrap();
    let (status, body) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/search/answer")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"question":"quorum","limit":4}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body={body}");
    assert_eq!(body["answer"], "");
    assert_eq!(body["citations"], json!([]));
}

#[tokio::test]
async fn test_list_title_format() {
    let (app, state, _) = app().await;
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Algorithms".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    state
        .store
        .create_question(mcq(&subject.id, "t1"))
        .await
        .unwrap();

    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/tests")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    state
        .store
        .set_install_flag("test_list", true)
        .await
        .unwrap();
    let (status, created) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/tests")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject.id,
                    "source_ids": [],
                    "topic_ids": [],
                    "question_count": 1,
                    "time_limit_s": null,
                    "kinds": {"mcq_pct": 100, "written_pct": 0},
                    "cognitive_mix": {"recall": 100, "understand": 0, "apply": 0, "analyze": 0},
                    "include_gold": true,
                    "use_existing": true,
                    "pass_mark": 0.7,
                    "feedback_timing": "end",
                    "navigation": "free",
                    "focus_mode": false,
                    "title": "Quiz A",
                    "format": "short_quiz"
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["title"], "Quiz A");
    assert_eq!(created["format"], "short_quiz");

    let (status, list) = send(
        &app,
        Request::builder()
            .uri("/tests")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list[0]["title"], "Quiz A");
    assert_eq!(list[0]["answered_count"], 0);
    assert_eq!(list[0]["exit_count"], 0);
}
