use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Duration, Utc};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use storage::{
    AttemptRepository, CardStateRepository, DailyActivityRepository, LearningSettingsRepository,
    NewAttemptRow, NewReviewLogRow, NewTopicRow, QuestionRepository, ReviewLogRepository,
    SourceRepository, SubjectRepository,
};
use study_core::{
    CardState, FakeClock, LearningSettingsPatch, NewQuestion, NewSource, QuestionKind,
};
use tower::ServiceExt;

async fn app() -> (axum::Router, api::AppState, Arc<FakeClock>) {
    let start = DateTime::parse_from_rfc3339("2026-11-21T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let fake = Arc::new(FakeClock::new(start));
    let store = storage::connect_with_clock("sqlite::memory:", fake.clone() as Arc<dyn study_core::Clock>)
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
    let bytes = response.into_body().collect().await.expect("body").to_bytes();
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

fn card(question_id: &str, due: &str, stability: f64, state_name: &str) -> CardState {
    CardState {
        id: String::new(),
        question_id: question_id.to_owned(),
        due: due.to_owned(),
        stability,
        difficulty: 5.0,
        state: state_name.into(),
        reps: 2,
        lapses: 0,
        last_review: Some("2026-11-21T12:00:00Z".into()),
        created_at: String::new(),
        updated_at: String::new(),
    }
}

async fn attempt(state: &api::AppState, question_id: &str, score: f32) -> String {
    state
        .store
        .create_attempt(NewAttemptRow {
            question_id: question_id.to_owned(),
            session_id: None,
            test_id: None,
            answer_text: None,
            selected_option: Some("a".into()),
            score,
            verdict: "correct".into(),
            feedback: json!({}),
            graded_by: "exact".into(),
            confidence: None,
            time_taken_ms: None,
        })
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn flashcards_preview_bury_and_single_card() {
    let (app, state, clock) = app().await;
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Cards".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let kept = state.store.create_question(mcq(&subject.id, "keep")).await.unwrap();
    let other = state.store.create_question(mcq(&subject.id, "other")).await.unwrap();
    state
        .store
        .upsert(card(&kept.id, "2026-11-20T08:00:00Z", 21.0, "review"))
        .await
        .unwrap();
    let before = state.store.get_by_question(&kept.id).await.unwrap().unwrap().due;

    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions/missing/preview")
            .header("content-type", "application/json")
            .body(Body::from(json!({"question_id": kept.id}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/cards/{}/bury", kept.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state.store.set_install_flag("flashcard_ratings", true).await.unwrap();
    let (status, created) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject.id,
                    "scope": {"source_ids": [], "topic_ids": [], "question_ids": [kept.id]},
                    "grounding_mode": "notes",
                    "burst_size": 4,
                    "mode": "practice"
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let session_id = created["id"].as_str().unwrap();
    let (status, preview) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/sessions/{session_id}/preview"))
            .header("content-type", "application/json")
            .body(Body::from(json!({"question_id": kept.id}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(preview["intervals"].get("again").is_some());
    assert!(preview["intervals"].get("hard").is_some());
    assert!(preview["intervals"].get("good").is_some());
    assert!(preview["intervals"].get("easy").is_some());
    assert_eq!(state.store.get_by_question(&kept.id).await.unwrap().unwrap().due, before);

    let (status, burst) = send(
        &app,
        Request::builder()
            .uri(format!("/sessions/{session_id}/burst"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(burst["questions"].as_array().unwrap().len(), 1);
    assert_eq!(burst["questions"][0]["id"], kept.id);
    assert_ne!(burst["questions"][0]["id"], other.id);

    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/sessions/{session_id}/answer"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"question_id": kept.id, "selected_option": "a", "rating": "again"}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let logs = state.store.list_for_question(&kept.id).await.unwrap();
    assert_eq!(logs.last().unwrap().rating, "again");

    let (status, buried) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/cards/{}/bury", kept.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(buried["buried_until"], "2026-11-22T00:00:00Z");
    let (status, queue) = send(
        &app,
        Request::builder().uri("/due-queue").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(queue.as_array().unwrap().iter().all(|row| row["question_id"] != kept.id));
    clock.advance(Duration::days(2));
    let (status, queue) = send(
        &app,
        Request::builder().uri("/due-queue").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(queue.as_array().unwrap().iter().any(|row| row["question_id"] == kept.id));
}

#[tokio::test]
async fn exam_date_clear_and_readiness() {
    let (app, state, _clock) = app().await;
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Exam".into(),
            description: None,
            category: Some("computer_science".into()),
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let (status, listed) = send(
        &app,
        Request::builder().uri("/subjects").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(listed[0].get("exam_on").is_none());
    let (status, _) = send(
        &app,
        Request::builder()
            .method("DELETE")
            .uri(format!("/learning-settings/overrides?subject_id={}", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(
        &app,
        Request::builder().uri("/tests/upcoming").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state.store.set_install_flag("exam_plan", true).await.unwrap();
    state.store.set_install_flag("curriculum", true).await.unwrap();
    let (status, _) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri("/learning-settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({"desired_retention": 0.9}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri(format!("/learning-settings?subject_id={}", subject.id))
            .header("content-type", "application/json")
            .body(Body::from(json!({"desired_retention": 0.99}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, cleared) = send(
        &app,
        Request::builder()
            .method("DELETE")
            .uri(format!("/learning-settings/overrides?subject_id={}", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cleared["settings"]["desired_retention"], 0.9);
    assert_eq!(cleared["sources"]["desired_retention"], "user");

    let (status, _) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri(format!("/subjects/{}", subject.id))
            .header("content-type", "application/json")
            .body(Body::from(json!({"exam_on": "not-a-date"}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri(format!("/subjects/{}", subject.id))
            .header("content-type", "application/json")
            .body(Body::from(json!({"exam_on": "2026-11-29"}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for index in 0..24 {
        let question = state
            .store
            .create_question(mcq(&subject.id, &format!("m{index}")))
            .await
            .unwrap();
        state
            .store
            .upsert(card(&question.id, "2026-11-20T08:00:00Z", 21.0, "review"))
            .await
            .unwrap();
        attempt(&state, &question.id, 1.0).await;
    }
    let weak = state.store.create_question(mcq(&subject.id, "weak")).await.unwrap();
    state
        .store
        .upsert(card(&weak.id, "2026-11-20T08:00:00Z", 1.0, "learning"))
        .await
        .unwrap();
    for _ in 0..6 {
        attempt(&state, &weak.id, 0.0).await;
    }

    let (status, upcoming) = send(
        &app,
        Request::builder()
            .uri(format!("/tests/upcoming?subject_id={}", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(upcoming["days_until"], 8);
    assert_eq!(upcoming["readiness"], 88);
    assert_eq!(upcoming["band"], "strong");
    assert_eq!(upcoming["target"], 90);
}

#[tokio::test]
async fn mastery_syllabus_progress_and_score() {
    let (app, state, _clock) = app().await;
    let (status, dash) = send(
        &app,
        Request::builder().uri("/dashboard").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(dash.get("mastered_count").is_none());
    assert!(dash.get("knowledge_score").is_none());
    assert!(dash.get("gold_count").is_none());
    assert_eq!(dash["weakest_topics"].as_array().unwrap().len(), 0);

    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Syllabus".into(),
            description: None,
            category: Some("computer_science".into()),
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
            content_hash: "hash-notes".into(),
        })
        .await
        .unwrap();
    let (topics, _) = state
        .store
        .replace_source_content(
            &source.id,
            &[
                NewTopicRow {
                    title: "First".into(),
                    parent_temp_index: None,
                    position: 0,
                    is_core: true,
                    role: study_core::TopicRole::Core,
                    include_in_study: true,
                },
                NewTopicRow {
                    title: "Child".into(),
                    parent_temp_index: Some(0),
                    position: 1,
                    is_core: false,
                    role: study_core::TopicRole::Core,
                    include_in_study: true,
                },
            ],
            &[],
        )
        .await
        .unwrap();
    let mut strong = mcq(&subject.id, "strong");
    strong.topic_id = Some(topics[0].id.clone());
    strong.source_id = Some(source.id.clone());
    let strong_q = state.store.create_question(strong).await.unwrap();
    let mut weak = mcq(&subject.id, "weak");
    weak.topic_id = Some(topics[1].id.clone());
    weak.source_id = Some(source.id.clone());
    let weak_q = state.store.create_question(weak).await.unwrap();
    let skipped_q = state.store.create_question(mcq(&subject.id, "short")).await.unwrap();
    let mut learning = mcq(&subject.id, "learn");
    learning.topic_id = Some(topics[1].id.clone());
    let learning_q = state.store.create_question(learning).await.unwrap();
    state
        .store
        .upsert(card(&strong_q.id, "2026-11-20T08:00:00Z", 21.0, "review"))
        .await
        .unwrap();
    let mut lapsed = card(&weak_q.id, "2026-11-20T08:00:00Z", 4.0, "review");
    lapsed.lapses = 2;
    state.store.upsert(lapsed).await.unwrap();
    state
        .store
        .upsert(card(&skipped_q.id, "2026-11-20T08:00:00Z", 20.0, "review"))
        .await
        .unwrap();
    state
        .store
        .upsert(card(&learning_q.id, "2026-11-20T08:00:00Z", 40.0, "learning"))
        .await
        .unwrap();
    attempt(&state, &strong_q.id, 0.95).await;
    attempt(&state, &weak_q.id, 0.2).await;
    attempt(&state, &skipped_q.id, 1.0).await;
    attempt(&state, &learning_q.id, 1.0).await;
    attempt(&state, &weak_q.id, 0.9).await;

    state.store.set_install_flag("curriculum", true).await.unwrap();
    state.store.set_install_flag("gold_stats", true).await.unwrap();
    state.store.set_install_flag("knowledge_score", true).await.unwrap();

    let (status, dash) = send(
        &app,
        Request::builder().uri("/dashboard").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dash["mastered_count"], 1);
    assert!(dash["knowledge_score"].as_u64().is_some());
    assert_eq!(dash["weakest_topics"][0]["id"], topics[1].id);

    let (status, concepts) = send(
        &app,
        Request::builder().uri("/analytics/concepts").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(concepts["total"], 2);
    assert_eq!(concepts["mastered"], 1);

    let (status, tree) = send(
        &app,
        Request::builder()
            .uri(format!("/subjects/{}/syllabus", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tree["total_topics"], 2);
    assert_eq!(tree["modules"][1]["parent_id"], topics[0].id);
    let (status, lapses) = send(
        &app,
        Request::builder()
            .uri(format!("/subjects/{}/syllabus?lapses=true", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(lapses["modules"].as_array().unwrap().len(), 1);
    assert_eq!(lapses["total_topics"], 2);

    let (status, progress) = send(
        &app,
        Request::builder()
            .uri(format!("/subjects/{}/progress", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(progress["chapter_id"], topics[1].id);
    assert_eq!(progress["note_count"], 1);
    let (status, resume) = send(
        &app,
        Request::builder()
            .uri(format!("/subjects/{}/resume", subject.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(resume["topic_ids"][0], progress["chapter_id"]);

    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject.id,
                    "scope": {"source_ids": [], "topic_ids": [topics[1].id], "question_ids": []},
                    "grounding_mode": "notes",
                    "mode": "practice"
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(session["scope"]["topic_ids"][0], topics[1].id);

    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/questions/{}/gold", strong_q.id))
            .header("content-type", "application/json")
            .body(Body::from(json!({"is_gold": true}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let facts = state.store.gold_facts().await.unwrap();
    let gold = facts.iter().find(|row| row.id == strong_q.id).unwrap();
    assert_eq!(gold.gold_at.as_deref(), Some("2026-11-21T12:00:00Z"));
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/questions/{}/gold", strong_q.id))
            .header("content-type", "application/json")
            .body(Body::from(json!({"is_gold": false}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let facts = state.store.gold_facts().await.unwrap();
    assert!(facts.iter().find(|row| row.id == strong_q.id).unwrap().gold_at.is_none());
}

#[tokio::test]
async fn retention_series_and_deck_export() {
    let (app, state, _clock) = app().await;
    state
        .store
        .upsert_increment(
            "2026-11-21",
            storage::ActivityIncrement {
                questions_answered: 2,
                points_earned: 20,
                minutes_studied: 5,
                goal_met: false,
            },
        )
        .await
        .unwrap();
    state
        .store
        .upsert_increment(
            "2026-11-20",
            storage::ActivityIncrement {
                questions_answered: 1,
                points_earned: 4,
                minutes_studied: 1,
                goal_met: false,
            },
        )
        .await
        .unwrap();
    let (status, rows) = send(
        &app,
        Request::builder().uri("/daily-activity").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(rows[0].get("cards_mastered").is_none());
    let (status, _) = send(
        &app,
        Request::builder().uri("/analytics/retention").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(
        &app,
        Request::builder().uri("/exports/deck").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Deck".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let empty = state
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
    let mut ratings = ["good", "easy", "good", "again"];
    for (index, rating) in ratings.iter_mut().enumerate() {
        let question = state
            .store
            .create_question(mcq(&subject.id, &format!("r{index}")))
            .await
            .unwrap();
        let attempt_id = if index == 0 {
            state
                .store
                .upsert(card(&question.id, "2026-11-22T00:00:00Z", 21.0, "review"))
                .await
                .unwrap();
            attempt(&state, &question.id, 1.0).await
        } else {
            attempt(&state, &question.id, 1.0).await
        };
        state
            .store
            .create(NewReviewLogRow {
                question_id: question.id,
                attempt_id,
                rating: (*rating).into(),
                state_before: "review".into(),
                state_after: "review".into(),
                scheduled_days: 3.0,
                elapsed_days: 1.0,
            })
            .await
            .unwrap();
    }

    state.store.set_install_flag("retention_series", true).await.unwrap();
    state.store.set_install_flag("curriculum", true).await.unwrap();
    state.store.set_install_flag("deck_export", true).await.unwrap();
    let (status, body) = send(
        &app,
        Request::builder().uri("/analytics/retention").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!((body["retention"].as_f64().unwrap() - 0.75).abs() < 1e-9);
    let (status, rows) = send(
        &app,
        Request::builder().uri("/daily-activity").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let quiet = rows.as_array().unwrap().iter().find(|row| row["date"] == "2026-11-20").unwrap();
    assert!(quiet["retention"].is_null());
    let today = rows.as_array().unwrap().iter().find(|row| row["date"] == "2026-11-21").unwrap();
    assert!(today["cards_mastered"].as_i64().unwrap() >= 1);
    let (status, dash) = send(
        &app,
        Request::builder().uri("/dashboard").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let point = dash["accuracy_trend"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["date"] == "2026-11-21")
        .unwrap();
    assert_eq!(point["value"], 10.0);

    let (status, deck) = send(
        &app,
        Request::builder().uri("/exports/deck").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(deck["cards"].as_array().unwrap().iter().any(|row| row["state"] == "review"));
    assert!(deck.get("correct_option").is_none());
    assert!(deck.get("ip").is_none());
    let (status, empty_deck) = send(
        &app,
        Request::builder()
            .uri(format!("/exports/deck?subject_id={}", empty.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(empty_deck["cards"].as_array().unwrap().len(), 0);
    let (status, exported) = send(
        &app,
        Request::builder().uri("/export").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(exported.get("subjects").is_some());
    assert!(exported.get("settings").is_some());
    assert!(exported.get("profiles").is_some());
}

#[tokio::test]
async fn bury_uses_iana_next_local_midnight() {
    let (app, state, _clock) = app().await;
    state.store.set_install_flag("flashcard_ratings", true).await.unwrap();
    LearningSettingsRepository::update_user_patch(
        &state.store,
        LearningSettingsPatch {
            timezone: Some("Africa/Nairobi".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let subject = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Tz".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let question = state
        .store
        .create_question(mcq(&subject.id, "bury me"))
        .await
        .unwrap();
    // FakeClock is 2026-11-21T12:00:00Z. Nairobi next midnight = 2026-11-21T21:00:00Z.
    let (status, buried) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/cards/{}/bury", question.id))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(buried["buried_until"], "2026-11-21T21:00:00Z");
}
