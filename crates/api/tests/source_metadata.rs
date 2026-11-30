use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use storage::{AiProviderRepository, NewAiProvider};
use tower::ServiceExt;

async fn app() -> (axum::Router, storage::Store, tempfile::TempDir) {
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
    let router = api::router(
        api::AppState::new(store.clone(), files.path().to_path_buf(), 10 * 1024 * 1024),
        &[],
    );
    (router, store, files)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = response.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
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

async fn subject(app: &axum::Router) -> String {
    let response = app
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
    json_body(response).await["id"].as_str().unwrap().to_owned()
}

async fn upload(app: &axum::Router, subject_id: &str, name: &str, bytes: &[u8]) -> Value {
    let (content_type, body) = multipart(subject_id, name, bytes);
    let response = app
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
    assert_eq!(response.status(), StatusCode::CREATED);
    json_body(response).await
}

async fn wait_source(app: &axum::Router, id: &str) -> Value {
    for _ in 0..40 {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/sources/{id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = json_body(response).await;
        if body["status"] == "ready" || body["status"] == "failed" {
            return body;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("source not finished");
}

#[tokio::test]
async fn metadata_off_hides_fields_and_summary() {
    let (app, _store, _files) = app().await;
    let subject_id = subject(&app).await;
    let notes = b"# Gravity\n\nGravity pulls masses together with force.\n";
    let created = upload(&app, &subject_id, "gravity.md", notes).await;
    assert!(created.get("bytes").is_none());
    assert!(created.get("page_count").is_none());
    assert!(created.get("author").is_none());
    let summary = app
        .oneshot(
            Request::builder()
                .uri("/library/summary")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(summary.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn metadata_on_sums_bytes_and_drops_tombstones() {
    let (app, store, _files) = app().await;
    store.set_install_flag("source_metadata", true).await.unwrap();
    let subject_id = subject(&app).await;
    let notes = b"# Gravity\n\nGravity pulls masses together with force.\n";
    let first = upload(&app, &subject_id, "gravity.md", notes).await;
    assert_eq!(first["bytes"], notes.len() as i64);
    let ready = wait_source(&app, first["id"].as_str().unwrap()).await;
    assert!(ready["page_count"].is_null());
    assert!(ready["author"].is_null());
    assert_eq!(ready["bytes"], notes.len() as i64);

    let pdf = b"not a pdf";
    let second = upload(&app, &subject_id, "broken.pdf", pdf).await;
    assert_eq!(second["bytes"], pdf.len() as i64);
    let third_bytes = b"# Orbit\n\nOrbit is falling sideways.\n";
    let third = upload(&app, &subject_id, "orbit.md", third_bytes).await;

    let summary = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/library/summary")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(summary.status(), StatusCode::OK);
    let body = json_body(summary).await;
    let expected = notes.len() + pdf.len() + third_bytes.len();
    assert_eq!(body["storage_used"], expected as i64);
    assert_eq!(body["source_count"], 3);
    assert_eq!(body["storage_quota"], 10 * 1024 * 1024 * 10);

    let deleted = app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/sources/{}", third["id"].as_str().unwrap()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let after = app
        .oneshot(
            Request::builder()
                .uri("/library/summary")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let after_body = json_body(after).await;
    assert_eq!(
        after_body["storage_used"],
        (notes.len() + pdf.len()) as i64
    );
    assert_eq!(after_body["source_count"], 2);
}
