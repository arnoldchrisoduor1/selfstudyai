use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use storage::{
    AiProviderRepository, FinalTestRepository, NewAiProvider, NewFinalTestRow, NewQuestion,
    QuestionRepository, SourceRepository, StudySessionRepository, SubjectRepository,
    TestQuestionRepository,
};
use study_core::{QuestionKind, SessionScope};
use tower::ServiceExt;

async fn state_and_app() -> (api::AppState, axum::Router, storage::Store, tempfile::TempDir) {
    let store = storage::connect("sqlite::memory:").await.expect("db");
    let _ = store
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
        .expect("provider");
    let files = tempfile::tempdir().expect("tmpdir");
    let state = api::AppState::new(store.clone(), files.path().to_path_buf(), 10 * 1024 * 1024);
    let app = api::router(state.clone(), &[]);
    (state, app, store, files)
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

async fn answer_one(state: &api::AppState) -> String {
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Outbox".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .expect("subject");
    let question = state
        .store
        .create_question(mcq(&subject.id, "2+2"))
        .await
        .expect("question");
    let session = state
        .store
        .create_session(
            study_core::NewStudySession {
                subject_id: subject.id,
                scope: SessionScope {
                    topic_ids: vec![],
                    source_ids: vec![],
                    question_ids: vec![],
                },
                grounding_mode: "notes".into(),
                burst_size: Some(1),
                mode: Some("practice".into()),
            },
            1,
        )
        .await
        .expect("session");
    state
        .store
        .add_session_questions(&session.id, std::slice::from_ref(&question.id), 0, Some("new"))
        .await
        .expect("link");
    let response = api::services::submit_answer(
        state,
        &session.id,
        &question.id,
        None,
        Some("a".into()),
        None,
        None,
    )
    .await
    .expect("answer");
    response.attempt.id
}

async fn wait_marked(store: &storage::Store) {
    for _ in 0..40 {
        let rows = store.list_outbox().await.expect("list");
        if !rows.is_empty() && rows.iter().all(|row| row.delivered_at.is_some()) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("outbox rows stayed undelivered");
}

fn multipart(subject_id: &str, file_name: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let boundary = "----boundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"subject_id\"\r\n\r\n{subject_id}\r\n").as_bytes(),
    );
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: text/plain\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

#[tokio::test]
async fn outbox_off_answer_writes_nothing() {
    let (state, _app, store, _files) = state_and_app().await;
    let attempt_id = answer_one(&state).await;
    assert!(!attempt_id.is_empty());
    assert!(store.list_outbox().await.unwrap().is_empty());
}

#[tokio::test]
async fn outbox_on_answer_and_points() {
    let (state, _app, store, _files) = state_and_app().await;
    store.set_install_flag("outbox", true).await.unwrap();
    answer_one(&state).await;
    wait_marked(&store).await;
    let rows = store.list_outbox().await.unwrap();
    let types: Vec<_> = rows.iter().map(|row| row.event_type.as_str()).collect();
    assert!(types.contains(&study_core::EVENT_QUESTION_ANSWERED));
    assert!(types.contains(&study_core::EVENT_POINTS_AWARDED));
    let answered = rows
        .iter()
        .find(|row| row.event_type == study_core::EVENT_QUESTION_ANSWERED)
        .unwrap();
    let payload: Value = serde_json::from_str(&answered.payload).unwrap();
    assert!(!payload["attempt_id"].as_str().unwrap().is_empty());
    assert!(!payload["question_id"].as_str().unwrap().is_empty());
    assert!(payload.get("ip").is_none());
}

#[tokio::test]
async fn outbox_on_ingest_ready_and_failed_skips() {
    let (_state, app, store, _files) = state_and_app().await;
    store.set_install_flag("outbox", true).await.unwrap();
    let subject = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/subjects")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"name":"Physics","description":null}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    let subject_id = json_body(subject).await["id"].as_str().unwrap().to_owned();
    let notes = b"# Gravity\n\nGravity pulls masses together with force.\n";
    let (content_type, body) = multipart(&subject_id, "gravity.md", notes);
    let uploaded = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/sources")
                .header("content-type", content_type)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(uploaded.status(), StatusCode::CREATED);
    let source_id = json_body(uploaded).await["id"].as_str().unwrap().to_owned();
    for _ in 0..40 {
        let source = store.get_source(&source_id).await.unwrap().unwrap();
        if source.status == "ready" || source.status == "failed" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    wait_marked(&store).await;
    let rows = store.list_outbox().await.unwrap();
    assert_eq!(
        rows.iter()
            .filter(|row| row.event_type == study_core::EVENT_SOURCE_INGESTED)
            .count(),
        1
    );

    let (content_type, body) = multipart(&subject_id, "broken.pdf", b"not a pdf");
    let broken = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/sources")
                .header("content-type", content_type)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    let broken_id = json_body(broken).await["id"].as_str().unwrap().to_owned();
    for _ in 0..40 {
        let source = store.get_source(&broken_id).await.unwrap().unwrap();
        if source.status == "failed" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let rows = store.list_outbox().await.unwrap();
    assert_eq!(
        rows.iter()
            .filter(|row| row.event_type == study_core::EVENT_SOURCE_INGESTED)
            .count(),
        1
    );
}

#[tokio::test]
async fn outbox_on_test_submit_has_no_ip() {
    let (state, _app, store, _files) = state_and_app().await;
    store.set_install_flag("outbox", true).await.unwrap();
    let subject = store
        .create_subject(study_core::NewSubject {
            name: "Exam".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let question = store.create_question(mcq(&subject.id, "F=ma")).await.unwrap();
    let test = FinalTestRepository::create(
        &store,
        NewFinalTestRow {
            subject_id: subject.id.clone(),
            config: json!({
                "subject_id": subject.id,
                "source_ids": [],
                "topic_ids": [],
                "question_count": 1,
                "time_limit_s": 3600,
                "kinds": {"mcq_pct": 100, "written_pct": 0},
                "cognitive_mix": {"recall": 100, "understand": 0, "apply": 0, "analyze": 0},
                "include_gold": true,
                "use_existing": true,
                "pass_mark": 0.7,
                "feedback_timing": "end",
                "navigation": "free",
                "focus_mode": false
            }),
            time_limit_s: Some(3600),
        },
    )
    .await
    .unwrap();
    TestQuestionRepository::add_many(&store, &test.id, &[question.id])
        .await
        .unwrap();
    FinalTestRepository::start_test(&store, &test.id).await.unwrap();
    api::learning_services::submit_test(&state, &test.id)
        .await
        .unwrap();
    wait_marked(&store).await;
    let rows = store.list_outbox().await.unwrap();
    let submitted = rows
        .iter()
        .find(|row| row.event_type == study_core::EVENT_TEST_SUBMITTED)
        .expect("test event");
    let payload: Value = serde_json::from_str(&submitted.payload).unwrap();
    assert_eq!(payload["test_id"], test.id);
    assert!(payload.get("ip").is_none());
}

#[tokio::test]
async fn outbox_gold_flip_emits_once() {
    let (state, app, store, _files) = state_and_app().await;
    store.set_install_flag("outbox", true).await.unwrap();
    let subject = store
        .create_subject(study_core::NewSubject {
            name: "Gold".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let question = store.create_question(mcq(&subject.id, "Au")).await.unwrap();
    let same = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/questions/{}/gold", question.id))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"is_gold":false}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(same.status(), StatusCode::OK);
    assert!(store.list_outbox().await.unwrap().is_empty());
    let flipped = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/questions/{}/gold", question.id))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"is_gold":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(flipped.status(), StatusCode::OK);
    wait_marked(&store).await;
    let rows = store.list_outbox().await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].event_type, study_core::EVENT_QUESTION_GOLD_CHANGED);
    let payload: Value = serde_json::from_str(&rows[0].payload).unwrap();
    assert_eq!(payload["is_gold"], true);
    let _ = state;
}

#[tokio::test]
async fn startup_sweep_marks_undelivered() {
    let store = storage::connect("sqlite::memory:").await.unwrap();
    store
        .insert_outbox(None, study_core::EVENT_SOURCE_INGESTED, r#"{"source_id":"s"}"#)
        .await
        .unwrap();
    api::sweep(&store).await;
    let rows = store.list_outbox().await.unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].delivered_at.is_some());
}
