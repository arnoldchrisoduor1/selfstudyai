use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use storage::{
    AiProviderRepository, LearningSettingsRepository, NewAiProvider, NewChunkRow, NewTopicRow,
    SourceRepository, SubjectRepository,
};
use study_core::{FakeClock, LearningSettingsPatch, NewSource, TutorSettings};
use tower::ServiceExt;

async fn app() -> (axum::Router, api::AppState, Arc<FakeClock>) {
    let start = DateTime::parse_from_rfc3339("2026-06-05T18:00:00Z")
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

async fn send(app: &axum::Router, request: Request<Body>) -> (StatusCode, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body)
}

async fn send_text(app: &axum::Router, request: Request<Body>) -> (StatusCode, String) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn topic(state: &api::AppState, chunks: usize) -> (String, String) {
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Tutor".into(),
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
            title: "Notes".into(),
            kind: "notes".into(),
            file_name: "notes.md".into(),
            content_hash: format!("hash-{chunks}"),
        })
        .await
        .unwrap();
    let texts: Vec<NewChunkRow> = (0..chunks)
        .map(|i| NewChunkRow {
            topic_temp_index: 0,
            position: i as i32,
            text: format!("Passage {i} explains idea {i} with a distinct fact about rivers and maps."),
            token_count: 20,
            page_ref: None,
        })
        .collect();
    let (topics, _) = state
        .store
        .replace_source_content(
            &source.id,
            &[NewTopicRow {
                title: "Rivers".into(),
                parent_temp_index: None,
                position: 0,
                is_core: true,
                role: study_core::TopicRole::Core,
                include_in_study: true,
            }],
            &texts,
        )
        .await
        .unwrap();
    (subject.id, topics[0].id.clone())
}

fn patch_tutor(check_every: u32, cap: i32, idle: u32) -> LearningSettingsPatch {
    let tutor = TutorSettings {
        check_every_n_chunks: check_every,
        daily_points_cap: cap,
        idle_days: idle,
        max_depth: 3,
        max_reteach: 2,
        ..TutorSettings::default()
    };
    LearningSettingsPatch {
        timezone: Some("Africa/Nairobi".into()),
        tutor: Some(tutor),
        ..LearningSettingsPatch::default()
    }
}

async fn enable(state: &api::AppState) {
    state.store.set_install_flag("tutor_mode", true).await.unwrap();
}

async fn enable_mock_inference(state: &api::AppState) {
    state
        .store
        .set_install_flag("inference_mode", true)
        .await
        .unwrap();
    let provider = state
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
    state
        .store
        .set_inference_mode("byok", Some(provider.id.as_str()))
        .await
        .unwrap();
}

fn tutor_answer_json(
    action_id: &str,
    step: u64,
    question_id: &str,
    question: &Value,
    correct: bool,
) -> String {
    let kind = question
        .get("kind")
        .and_then(|value| value.as_str())
        .unwrap_or("written");
    if kind == "mcq" {
        json!({
            "action_id": action_id,
            "expected_step": step,
            "question_id": question_id,
            "selected_option": if correct { "Option A" } else { "Option B" },
        })
        .to_string()
    } else {
        let answer = if correct {
            question
                .get("stem")
                .and_then(|value| value.as_str())
                .and_then(|stem| stem.lines().last())
                .unwrap_or("Passage 0 explains idea 0 with a distinct fact about rivers and maps.")
        } else {
            "unrelated wrong answer"
        };
        json!({
            "action_id": action_id,
            "expected_step": step,
            "question_id": question_id,
            "answer_text": answer,
        })
        .to_string()
    }
}

#[tokio::test]
async fn tutor_flag_off_is_404() {
    let (app, _, _) = app().await;
    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/tutor/sessions")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn tutor_flow_checks_gate_cap_idle_and_chat() {
    let (app, state, clock) = app().await;
    enable(&state).await;
    enable_mock_inference(&state).await;
    LearningSettingsRepository::update_user_patch(&state.store, patch_tutor(2, 5, 7))
        .await
        .unwrap();
    let (subject_id, topic_id) = topic(&state, 4).await;

    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/tutor/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"subject_id": subject_id, "topic_id": topic_id}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(session["current_chunk"]["provenance"], "from_source");
    let id = session["session_id"].as_str().unwrap().to_owned();
    let mut step = session["step"].as_u64().unwrap();

    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/act"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"got_it","action_id":"stale","expected_step":99}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, advanced) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/act"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"got_it","action_id":"g1","expected_step":step}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, replay) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/act"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"got_it","action_id":"g1","expected_step":step}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replay["replayed"], true);
    assert_eq!(replay["step"], advanced["step"]);
    step = advanced["step"].as_u64().unwrap();

    let (status, checked) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/act"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"got_it","action_id":"g2","expected_step":step}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(checked["phase"], "pending_check");
    let question_id = checked["pending_check"]["question"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    step = checked["step"].as_u64().unwrap();
    let checks_before = checked["checks_served"].as_u64().unwrap();

    let missed_question = checked["pending_check"]["question"].clone();
    let (status, missed) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/answer"))
            .header("content-type", "application/json")
            .body(Body::from(tutor_answer_json(
                "miss",
                step,
                &question_id,
                &missed_question,
                false,
            )))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(missed["phase"], "pending_check");
    assert_eq!(missed["pending_check"]["is_reteach_followup"], true);
    assert_eq!(missed["checks_served"], checks_before);
    step = missed["step"].as_u64().unwrap();

    let (status, skipped) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/act"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"skip_check","action_id":"skip","expected_step":step}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(skipped["phase"], "pending_check");

    let (status, points) = send(
        &app,
        Request::builder()
            .uri("/points-ledger")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let before_pass = points.as_array().unwrap().len();

    // Next check covers a later passage, so the stem is not the missed check.
    step = skipped["step"].as_u64().unwrap();
    let (status, one) = act(&app, &id, "got_it", "pay1", step).await;
    assert_eq!(status, StatusCode::OK);
    step = one["step"].as_u64().unwrap();
    let (status, two) = act(&app, &id, "got_it", "pay2", step).await;
    assert_eq!(status, StatusCode::OK);
    let q2 = two["pending_check"]["question"]["id"].as_str().unwrap();
    step = two["step"].as_u64().unwrap();
    let q2_question = two["pending_check"]["question"].clone();
    let (status, passed) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/answer"))
            .header("content-type", "application/json")
            .body(Body::from(tutor_answer_json("ok", step, q2, &q2_question, true)))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, points) = send(
        &app,
        Request::builder()
            .uri("/points-ledger")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let amounts: Vec<i64> = points
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["amount"].as_i64().unwrap())
        .collect();
    assert!(amounts.contains(&5), "cap clips to 5: {amounts:?}");
    let capped_len = points.as_array().unwrap().len();
    assert!(capped_len > before_pass);

    // Same-day near-duplicate stem pays 0. Then Nairobi midnight opens a new cap.
    step = passed["step"].as_u64().unwrap();
    let (status, again) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/restart"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"restart","action_id":"re2","expected_step":step}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    step = again["step"].as_u64().unwrap();
    let (status, a) = act(&app, &id, "got_it", "dg1", step).await;
    assert_eq!(status, StatusCode::OK);
    step = a["step"].as_u64().unwrap();
    let (status, b) = act(&app, &id, "got_it", "dg2", step).await;
    assert_eq!(status, StatusCode::OK);
    let q3 = b["pending_check"]["question"]["id"].as_str().unwrap();
    step = b["step"].as_u64().unwrap();
    let q3_question = b["pending_check"]["question"].clone();
    let (status, dup) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/answer"))
            .header("content-type", "application/json")
            .body(Body::from(tutor_answer_json("dup", step, q3, &q3_question, true)))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let _ = dup;
    let (status, mid) = send(
        &app,
        Request::builder()
            .uri("/points-ledger")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mid_len = mid.as_array().unwrap().len();
    assert_eq!(mid_len, capped_len, "near-duplicate stem awards 0");

    clock.advance(chrono::Duration::hours(6));
    step = dup["step"].as_u64().unwrap();
    let (status, next_day) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/restart"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"restart","action_id":"re3","expected_step":step}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    step = next_day["step"].as_u64().unwrap();
    let (status, c) = act(&app, &id, "got_it", "ng1", step).await;
    assert_eq!(status, StatusCode::OK);
    step = c["step"].as_u64().unwrap();
    let (status, d) = act(&app, &id, "got_it", "ng2", step).await;
    assert_eq!(status, StatusCode::OK);
    let q4 = d["pending_check"]["question"]["id"].as_str().unwrap();
    step = d["step"].as_u64().unwrap();
    let q4_question = d["pending_check"]["question"].clone();
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/answer"))
            .header("content-type", "application/json")
            .body(Body::from(tutor_answer_json(
                "newday",
                step,
                q4,
                &q4_question,
                true,
            )))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, later) = send(
        &app,
        Request::builder()
            .uri("/points-ledger")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(later.as_array().unwrap().len() > mid_len);

    let (status, chat_step) = send(
        &app,
        Request::builder()
            .uri(format!("/tutor/sessions/{id}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let step_before_chat = chat_step["step"].clone();
    let (status, sse) = send_text(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/chat"))
            .header("content-type", "application/json")
            .body(Body::from(json!({"text":"why rivers?"}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(sse.contains("data:"));
    let (status, after_chat) = send(
        &app,
        Request::builder()
            .uri(format!("/tutor/sessions/{id}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after_chat["step"], step_before_chat);
    assert!(after_chat["messages"].as_array().unwrap().len() >= 2);

    let (status, blocked) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/simulate-block"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(blocked["credit_blocked"], true);
    let (status, _) = act(&app, &id, "got_it", "blocked", blocked["step"].as_u64().unwrap()).await;
    assert_eq!(status, StatusCode::PAYMENT_REQUIRED);

    clock.advance(chrono::Duration::days(8));
    let (status, listed) = send(
        &app,
        Request::builder()
            .uri("/tutor/sessions")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ended = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == id)
        .unwrap();
    assert!(ended["ended_at"].is_string());

    clock.advance(chrono::Duration::days(31));
    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/tutor/sessions")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, pruned) = send(
        &app,
        Request::builder()
            .uri(format!("/tutor/sessions/{id}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pruned["messages"].as_array().unwrap().len(), 0);
    let (status, ledger) = send(
        &app,
        Request::builder()
            .uri("/points-ledger")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!ledger.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn tutor_gate_fail_and_pass() {
    let (app, state, _) = app().await;
    enable(&state).await;
    enable_mock_inference(&state).await;
    LearningSettingsRepository::update_user_patch(&state.store, patch_tutor(2, 75, 7))
        .await
        .unwrap();
    let (subject_id, topic_id) = topic(&state, 2).await;
    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/tutor/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"subject_id": subject_id, "topic_id": topic_id}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = session["session_id"].as_str().unwrap().to_owned();
    let mut step = session["step"].as_u64().unwrap();
    let (status, a) = act(&app, &id, "got_it", "a", step).await;
    assert_eq!(status, StatusCode::OK);
    step = a["step"].as_u64().unwrap();
    let (status, b) = act(&app, &id, "got_it", "b", step).await;
    assert_eq!(status, StatusCode::OK);
    step = b["step"].as_u64().unwrap();
    let (status, failed) = act(&app, &id, "skip_check", "sk", step).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(failed["phase"], "gate_failed");
    assert_eq!(failed["needs_review"], true);
    assert!(failed["application_question"].is_null());

    step = failed["step"].as_u64().unwrap();
    let (status, restarted) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/restart"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action":"restart","action_id":"r","expected_step":step}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restarted["needs_review"], true);
    step = restarted["step"].as_u64().unwrap();
    let (status, a) = act(&app, &id, "got_it", "p1", step).await;
    assert_eq!(status, StatusCode::OK);
    step = a["step"].as_u64().unwrap();
    let (status, b) = act(&app, &id, "got_it", "p2", step).await;
    assert_eq!(status, StatusCode::OK);
    let q = b["pending_check"]["question"]["id"].as_str().unwrap();
    step = b["step"].as_u64().unwrap();
    let gate_question = b["pending_check"]["question"].clone();
    let (status, passed) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/answer"))
            .header("content-type", "application/json")
            .body(Body::from(tutor_answer_json("pass", step, q, &gate_question, true)))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(passed["phase"], "gate_passed");
    assert_eq!(passed["needs_review"], false);
    assert!(passed["application_question"]["id"].is_string());
    let app_q = passed["application_question"]["id"].as_str().unwrap();
    let app_question = passed["application_question"].clone();
    step = passed["step"].as_u64().unwrap();
    let (status, done) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/answer"))
            .header("content-type", "application/json")
            .body(Body::from(tutor_answer_json("app", step, app_q, &app_question, true)))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(done["phase"], "topic_done");
}

#[tokio::test]
async fn tutor_go_deeper_uses_source_not_canned_template() {
    let (app, state, _) = app().await;
    enable(&state).await;
    let (subject_id, topic_id) = topic(&state, 1).await;
    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/tutor/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"subject_id": subject_id, "topic_id": topic_id}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = session["session_id"].as_str().unwrap();
    let step = session["step"].as_u64().unwrap();
    let (status, deeper) = act(&app, id, "go_deeper", "deep", step).await;
    assert_eq!(status, StatusCode::OK);
    let text = deeper["current_chunk"]["text"].as_str().unwrap_or("");
    assert!(!text.contains("replication alone is not enough"));
    assert!(text.contains("AI explanations unavailable"));
    assert!(text.contains("Passage 0"));
}

#[tokio::test]
async fn tutor_go_deeper_stops_at_max_depth() {
    let (app, state, _) = app().await;
    enable(&state).await;
    LearningSettingsRepository::update_user_patch(&state.store, patch_tutor(3, 75, 7))
        .await
        .unwrap();
    let (subject_id, topic_id) = topic(&state, 1).await;
    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/tutor/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"subject_id": subject_id, "topic_id": topic_id}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = session["session_id"].as_str().unwrap();
    let mut step = session["step"].as_u64().unwrap();
    for i in 0..3 {
        let (status, next) = act(&app, id, "go_deeper", &format!("d{i}"), step).await;
        assert_eq!(status, StatusCode::OK);
        step = next["step"].as_u64().unwrap();
    }
    let (status, _) = act(&app, id, "go_deeper", "d4", step).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn tutor_empty_source_is_supplemented() {
    let (app, state, _) = app().await;
    enable(&state).await;
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Empty".into(),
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
            title: "Blank".into(),
            kind: "notes".into(),
            file_name: "blank.md".into(),
            content_hash: "blank".into(),
        })
        .await
        .unwrap();
    let (topics, _) = state
        .store
        .replace_source_content(
            &source.id,
            &[NewTopicRow {
                title: "Gap".into(),
                parent_temp_index: None,
                position: 0,
                is_core: false,
                role: study_core::TopicRole::Core,
                include_in_study: true,
            }],
            &[],
        )
        .await
        .unwrap();
    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/tutor/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"subject_id": subject.id, "topic_id": topics[0].id}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(session["current_chunk"]["provenance"], "supplemented");
}

#[tokio::test]
async fn parent_topic_lesson_uses_child_passages_and_skips_exercises() {
    let (app, state, _) = app().await;
    enable(&state).await;
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Nested".into(),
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
            title: "Book".into(),
            kind: "notes".into(),
            file_name: "book.pdf".into(),
            content_hash: "nested-book".into(),
        })
        .await
        .unwrap();
    let (topics, _) = state
        .store
        .replace_source_content(
            &source.id,
            &[
                NewTopicRow {
                    title: "Chapter".into(),
                    parent_temp_index: None,
                    position: 0,
                    is_core: true,
                    role: study_core::TopicRole::Core,
                    include_in_study: true,
                },
                NewTopicRow {
                    title: "Section".into(),
                    parent_temp_index: Some(0),
                    position: 0,
                    is_core: true,
                    role: study_core::TopicRole::Core,
                    include_in_study: true,
                },
                NewTopicRow {
                    title: "Exercises".into(),
                    parent_temp_index: Some(0),
                    position: 1,
                    is_core: false,
                    role: study_core::TopicRole::Exercises,
                    include_in_study: true,
                },
            ],
            &[
                NewChunkRow {
                    topic_temp_index: 1,
                    position: 0,
                    text: "Section fact about indexes and replication.".into(),
                    token_count: 8,
                    page_ref: None,
                },
                NewChunkRow {
                    topic_temp_index: 2,
                    position: 0,
                    text: "Exercise drill that must stay out of the lesson.".into(),
                    token_count: 8,
                    page_ref: None,
                },
            ],
        )
        .await
        .unwrap();
    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/tutor/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject.id,
                    "topic_ids": [topics[0].id, topics[1].id]
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let text = session["current_chunk"]["text"].as_str().unwrap();
    assert_eq!(session["current_chunk"]["provenance"], "from_source");
    assert!(text.contains("Section fact about indexes"));
    assert!(!text.contains("Exercise drill"));

    let (list_status, listed) = send(
        &app,
        Request::builder()
            .uri("/tutor/sessions")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(list_status, StatusCode::OK);
    let scope = listed[0]["scope_topic_ids"].as_array().unwrap();
    let ids: Vec<&str> = scope.iter().filter_map(|v| v.as_str()).collect();
    assert!(ids.contains(&topics[0].id.as_str()));
    assert!(ids.contains(&topics[1].id.as_str()));
    assert!(!ids.iter().any(|id| *id == topics[2].id));
}

async fn act(app: &axum::Router, id: &str, action: &str, action_id: &str, step: u64) -> (StatusCode, Value) {
    send(
        app,
        Request::builder()
            .method("POST")
            .uri(format!("/tutor/sessions/{id}/act"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"action": action, "action_id": action_id, "expected_step": step}).to_string(),
            ))
            .unwrap(),
    )
    .await
}
