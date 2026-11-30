use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use storage::{
    AiProviderRepository, CardStateRepository, LearningSettingsRepository, NewAiProvider,
    QuestionRepository, SourceRepository, SubjectRepository,
};
use study_core::{CardState, FakeClock, LearningSettingsPatch, NewQuestion, QuestionKind};
use tower::ServiceExt;

async fn app() -> (axum::Router, api::AppState, tempfile::TempDir) {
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
    store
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
    let state = api::AppState::with_scheduler(
        store,
        files.path().to_path_buf(),
        64,
        Arc::new(learning::FsrsScheduler),
        Some(fake),
    );
    let router = api::router(state.clone(), &[]);
    (router, state, files)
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

async fn subject(app: &axum::Router, name: &str) -> String {
    let (status, body) = send(
        app,
        Request::builder()
            .method("POST")
            .uri("/subjects")
            .header("content-type", "application/json")
            .body(Body::from(json!({"name": name}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    body["id"].as_str().unwrap().to_owned()
}

fn multipart(subject_id: &str, file_name: &str, bytes: &[u8], extra: &[(&str, &str)]) -> (String, Vec<u8>) {
    let boundary = "----boundary";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"subject_id\"\r\n\r\n{subject_id}\r\n").as_bytes(),
    );
    for (name, value) in extra {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes(),
        );
    }
    body.extend_from_slice(
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

async fn upload(
    app: &axum::Router,
    subject_id: &str,
    name: &str,
    bytes: &[u8],
    extra: &[(&str, &str)],
) -> (StatusCode, Value) {
    let (content_type, body) = multipart(subject_id, name, bytes, extra);
    send(
        app,
        Request::builder()
            .method("POST")
            .uri("/sources")
            .header("content-type", content_type)
            .body(Body::from(body))
            .unwrap(),
    )
    .await
}

async fn wait_source(app: &axum::Router, id: &str) -> Value {
    for _ in 0..50 {
        let (status, body) = send(
            app,
            Request::builder()
                .uri(format!("/sources/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        if body["status"] == "ready" || body["status"] == "failed" {
            return body;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    panic!("source not finished");
}

fn card(question_id: &str, due: &str, stability: f64) -> CardState {
    CardState {
        id: String::new(),
        question_id: question_id.to_owned(),
        due: due.to_owned(),
        stability,
        difficulty: 5.0,
        state: "review".into(),
        reps: 1,
        lapses: 0,
        last_review: Some("2026-11-20T12:00:00Z".into()),
        created_at: String::new(),
        updated_at: String::new(),
    }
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

#[tokio::test]
async fn import_history_pages_tombstones() {
    let (app, state, _files) = app().await;
    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/sources/imports")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state.store.set_install_flag("import_history", true).await.unwrap();
    let subject_id = subject(&app, "Algorithms").await;
    let notes = b"Notes about sorting algorithms and big-O.";
    let (status, created) = upload(&app, &subject_id, "notes.md", notes, &[]).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_str().unwrap().to_owned();
    let _ = wait_source(&app, &id).await;
    let (status, _) = send(
        &app,
        Request::builder()
            .method("DELETE")
            .uri(format!("/sources/{id}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, page) = send(
        &app,
        Request::builder()
            .uri("/sources/imports?limit=50&offset=0")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["items"][0]["status"], "deleted");
    assert_eq!(page["items"][0]["file_name"], "notes.md");
    assert_eq!(page["items"][0]["subject_name"], "Algorithms");
    assert!(page["items"][0].get("bytes").is_none());
    assert_eq!(page["has_more"], false);

    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/sources/imports?limit=0")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn url_import_rejects_private_and_replays() {
    let (app, state, _files) = app().await;
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sources/url")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"subject_id":"x","url":"http://127.0.0.1/secret"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state.store.set_install_flag("url_import", true).await.unwrap();
    let subject_id = subject(&app, "Net").await;
    let (status, body) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sources/url")
            .header("content-type", "application/json")
            .body(Body::from(
                format!(r#"{{"subject_id":"{subject_id}","url":"http://127.0.0.1/secret"}}"#),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert_eq!(body["message"], "fetch failed");
    let sources = state.store.list_sources(None).await.unwrap();
    assert!(sources.is_empty());

    let (status, body) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sources/url")
            .header("content-type", "application/json")
            .body(Body::from(
                format!(r#"{{"subject_id":"{subject_id}","url":"ftp://example.com/a.txt"}}"#),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["message"], "url must be http or https");

    let hits = Arc::new(AtomicUsize::new(0));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let hits2 = hits.clone();
    std::thread::spawn(move || {
        for _ in 0..2 {
            let Ok((mut sock, _)) = listener.accept() else { break };
            let mut buf = [0u8; 2048];
            let _ = sock.read(&mut buf);
            hits2.fetch_add(1, Ordering::SeqCst);
            let payload = b"hello from the stub notes file";
            let header = format!(
                "HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            );
            let _ = sock.write_all(header.as_bytes());
            let _ = sock.write_all(payload);
        }
    });
    state
        .allow_private_url_fetch
        .store(true, Ordering::Relaxed);
    let raw = json!({"subject_id": subject_id, "url": format!("http://{addr}/notes.txt")}).to_string();
    let (status, created) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sources/url")
            .header("content-type", "application/json")
            .header("idempotency-key", "url-key-1")
            .body(Body::from(raw.clone()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert!(created["file_name"].as_str().unwrap().ends_with(".txt"));
    let (status, replay) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sources/url")
            .header("content-type", "application/json")
            .header("idempotency-key", "url-key-1")
            .body(Body::from(raw))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(replay["id"], created["id"]);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    let big = "x".repeat(80);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let mut buf = [0u8; 2048];
        let _ = sock.read(&mut buf);
        let header = format!(
            "HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            big.len()
        );
        let _ = sock.write_all(header.as_bytes());
        let _ = sock.write_all(big.as_bytes());
    });
    let (status, body) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sources/url")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"subject_id": subject_id, "url": format!("http://{addr}/big.txt")}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["message"], "file too large");
}

#[tokio::test]
async fn stages_cancel_during_read_then_retry() {
    let (app, state, _files) = app().await;
    state.store.set_install_flag("ingest_stages", true).await.unwrap();
    *state.ingest_cancel_stage.lock().unwrap() = Some("read".into());
    let subject_id = subject(&app, "Docs").await;
    let notes = b"A paragraph long enough to chunk for the pipeline.";
    let (status, created) = upload(&app, &subject_id, "chapter.md", notes, &[]).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_str().unwrap().to_owned();
    let failed = wait_source(&app, &id).await;
    assert_eq!(failed["error"], "cancelled");
    let stages = failed["stages"].as_array().unwrap();
    assert_eq!(stages[0]["name"], "upload");
    assert_eq!(stages[0]["status"], "succeeded");
    assert_eq!(stages[1]["status"], "failed");
    assert_eq!(stages[2]["status"], "queued");

    *state.ingest_cancel_stage.lock().unwrap() = None;
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri(format!("/sources/{id}/retry"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ready = wait_source(&app, &id).await;
    assert_eq!(ready["status"], "ready", "{ready}");
    assert_eq!(ready["stages"][4]["status"], "skipped");
}

#[tokio::test]
async fn image_ocr_is_fail_closed() {
    let (app, state, _files) = app().await;
    state.store.set_install_flag("ingest_stages", true).await.unwrap();
    let subject_id = subject(&app, "Scans").await;
    let png = b"\x89PNG\r\nnot-a-real-image";
    let (status, body) = upload(&app, &subject_id, "scan.png", png, &[]).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["message"], "unsupported type");
    assert!(state.store.list_sources(None).await.unwrap().is_empty());

    let (status, created) = upload(&app, &subject_id, "scan.png", png, &[("ocr", "true")]).await;
    assert_eq!(status, StatusCode::CREATED);
    let finished = wait_source(&app, created["id"].as_str().unwrap()).await;
    assert_eq!(finished["status"], "failed");
    assert_eq!(finished["error"], "ocr unavailable");
}

#[tokio::test]
async fn subject_taxonomy_hides_until_flag() {
    let (app, state, _files) = app().await;
    let (status, created) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/subjects")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"name":"Algebra","category":"Math","archived":true}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(created.get("category").is_none());
    assert!(created.get("archived").is_none());
    let id = created["id"].as_str().unwrap();
    let (status, listed) = send(
        &app,
        Request::builder().uri("/subjects").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(listed.as_array().unwrap().iter().any(|row| row["id"] == id));

    state
        .store
        .set_install_flag("subject_taxonomy", true)
        .await
        .unwrap();
    let (status, body) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/subjects")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"name":"Blank","category":" "}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let long = "x".repeat(65);
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/subjects")
            .header("content-type", "application/json")
            .body(Body::from(json!({"name":"Long","category": long}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, archived) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/subjects")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"name":"Old","category":"Math","level":"Intro","archived":true}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(archived["category"], "Math");
    assert_eq!(archived["archived"], true);
    let archived_id = archived["id"].as_str().unwrap();
    let (_, listed) = send(
        &app,
        Request::builder().uri("/subjects").body(Body::empty()).unwrap(),
    )
    .await;
    assert!(listed
        .as_array()
        .unwrap()
        .iter()
        .all(|row| row["id"] != archived_id));
    let (_, listed) = send(
        &app,
        Request::builder()
            .uri("/subjects?include_archived=true")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!(listed
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["id"] == archived_id));
}

#[tokio::test]
async fn review_load_forecast_and_batch() {
    let (app, state, _files) = app().await;
    let (status, body) = send(
        &app,
        Request::builder().uri("/due-queue").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.as_array().is_some());

    let algebra = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Algebra".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let geometry = state
        .store
        .create_subject(study_core::NewSubject {
            name: "Geometry".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
        .unwrap();
    let q1 = state.store.create_question(mcq(&algebra.id, "one")).await.unwrap();
    let q2 = state.store.create_question(mcq(&algebra.id, "two")).await.unwrap();
    let q3 = state.store.create_question(mcq(&geometry.id, "three")).await.unwrap();
    state
        .store
        .upsert(card(&q1.id, "2026-11-20T08:00:00Z", 10.0))
        .await
        .unwrap();
    state
        .store
        .upsert(card(&q2.id, "2026-11-20T09:00:00Z", 20.0))
        .await
        .unwrap();
    state
        .store
        .upsert(card(&q3.id, "2026-11-21T12:00:00Z", 4.0))
        .await
        .unwrap();

    state.store.set_install_flag("review_load", true).await.unwrap();
    let (status, queue) = send(
        &app,
        Request::builder().uri("/due-queue").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(queue.get("items").is_some());
    assert_eq!(queue["subjects_due"], 2);
    assert_eq!(queue["estimated_review_minutes"], 2);
    assert!(queue["items"][0].get("subject_id").is_some());
    assert!(queue["items"][0].get("question_title").is_some());

    let (status, dash) = send(
        &app,
        Request::builder().uri("/dashboard").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dash["estimated_review_minutes"], queue["estimated_review_minutes"]);
    assert_eq!(dash["subjects_due"], queue["subjects_due"]);

    let (status, subjects) = send(
        &app,
        Request::builder().uri("/subjects").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let algebra_row = subjects
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == algebra.id)
        .unwrap();
    assert_eq!(algebra_row["due_count"], 2);

    let later = state.store.create_question(mcq(&algebra.id, "later")).await.unwrap();
    state
        .store
        .upsert(card(&later.id, "2026-11-22T08:00:00Z", 30.0))
        .await
        .unwrap();
    let (status, forecast) = send(
        &app,
        Request::builder()
            .uri("/due-queue/forecast?days=7")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(forecast["timezone"], "UTC");
    assert_eq!(forecast["days"][0]["date"], "2026-11-21");
    assert_eq!(forecast["days"][0]["count"], 3);
    assert_eq!(forecast["days"][1]["date"], "2026-11-22");
    assert_eq!(forecast["days"][1]["count"], 1);

    let (status, _) = send(
        &app,
        Request::builder()
            .uri("/due-queue/forecast?days=0")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, batch) = send(
        &app,
        Request::builder()
            .uri("/due-queue/next-batch")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(batch["title"], "Algebra");
    assert_eq!(batch["reason"], "overdue");
    assert_eq!(batch["points_multiplier"], 1.0);

    let (status, projected) = send(
        &app,
        Request::builder()
            .uri("/due-queue/projection?desired_retention=0.9")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(projected["projected_daily_cards"].is_number());
}

#[tokio::test]
async fn fsrs_weights_reset_and_burst() {
    let (app, state, _files) = app().await;
    let (status, settings) = send(
        &app,
        Request::builder()
            .uri("/learning-settings")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(settings["settings"].get("fsrs_weights").is_none());

    let subject_id = subject(&app, "Reviews").await;
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject_id,
                    "scope": {"source_ids": [], "topic_ids": []},
                    "grounding_mode": "notes",
                    "mode": "review_due",
                    "burst_size": 21
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    state.store.set_install_flag("fsrs_model", true).await.unwrap();
    let weights: Vec<f64> = (0..17).map(|index| index as f64 / 10.0).collect();
    let (status, patched) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri("/learning-settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({"fsrs_weights": weights}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["settings"]["fsrs_weights"].as_array().unwrap().len(), 17);
    assert!(patched["settings"]["schedule_updated_at"].is_string());

    let short: Vec<f64> = vec![1.0; 16];
    let (status, _) = send(
        &app,
        Request::builder()
            .method("PATCH")
            .uri("/learning-settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({"fsrs_weights": short}).to_string()))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, still) = send(
        &app,
        Request::builder()
            .uri("/learning-settings")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(still["settings"]["fsrs_weights"].as_array().unwrap().len(), 17);

    let (status, reset) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/learning-settings/reset-fsrs")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(reset["settings"]["fsrs_weights"].is_null());
    assert_eq!(
        reset["settings"]["schedule_updated_at"],
        "2026-11-21T12:00:00Z"
    );

    let (status, session) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject_id,
                    "scope": {"source_ids": [], "topic_ids": []},
                    "grounding_mode": "notes",
                    "mode": "review_due",
                    "burst_size": 100
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    assert_eq!(session["burst_size"], 100);

    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/sessions")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "subject_id": subject_id,
                    "scope": {"source_ids": [], "topic_ids": []},
                    "grounding_mode": "notes",
                    "mode": "practice",
                    "burst_size": 21
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn optimize_needs_jobs_and_reviews() {
    let (app, state, _files) = app().await;
    let (status, _) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/learning-settings/optimize")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state.store.set_install_flag("fsrs_model", true).await.unwrap();
    let (status, body) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/learning-settings/optimize")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["message"], "jobs flag is off");

    state.store.set_install_flag("jobs", true).await.unwrap();
    let (status, accepted) = send(
        &app,
        Request::builder()
            .method("POST")
            .uri("/learning-settings/optimize")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let job_id = accepted["job_id"].as_str().unwrap().to_owned();
    let mut failed = None;
    for _ in 0..40 {
        let (status, job) = send(
            &app,
            Request::builder()
                .uri(format!("/jobs/{job_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        if job["status"] == "failed" || job["status"] == "succeeded" {
            failed = Some(job);
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    let job = failed.expect("job finished");
    assert_eq!(job["status"], "failed");
    assert_eq!(job["error"], "not enough reviews");
}

#[tokio::test]
async fn forecast_iana_and_invalid_timezone_labels() {
    let (app, state, _files) = app().await;
    state.store.set_install_flag("review_load", true).await.unwrap();

    LearningSettingsRepository::update_user_patch(
        &state.store,
        LearningSettingsPatch {
            timezone: Some("Africa/Nairobi".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let (status, forecast) = send(
        &app,
        Request::builder()
            .uri("/due-queue/forecast?days=3")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(forecast["timezone"], "Africa/Nairobi");
    // 12:00Z is 15:00 Nairobi → still 2026-11-21 local.
    assert_eq!(forecast["days"][0]["date"], "2026-11-21");

    LearningSettingsRepository::update_user_patch(
        &state.store,
        LearningSettingsPatch {
            timezone: Some("Not/ARealZone".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let (status, forecast) = send(
        &app,
        Request::builder()
            .uri("/due-queue/forecast?days=3")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(forecast["timezone"], "UTC");
}
