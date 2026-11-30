use std::path::Path;

use storage::{ChunkRepository, QuestionRepository, SourceRepository, SubjectRepository};

#[test]
fn production_seed_is_refused() {
    let err = api::seed::refuse_if_production("production").unwrap_err();
    assert_eq!(err, "seed refused in production");
    assert!(api::seed::refuse_if_production("development").is_ok());
}

#[test]
fn missing_fixture_and_empty_pipeline_fail_before_rows() {
    let missing = api::seed::prepare_file(Path::new("missing-seed.md")).unwrap_err();
    assert_eq!(missing, "seed fixture missing");
    assert!(api::seed::prepare(b"", "sample.md").is_err());
}

#[tokio::test]
async fn seed_is_idempotent_and_cites_real_chunks() {
    let store = storage::connect("sqlite::memory:").await.expect("db");
    let mut empty = api::seed::prepare_file(&api::seed::fixture_path()).expect("fixture");
    empty.subject_id = "seed-empty".into();
    empty.chunks.clear();
    let rejected = api::seed::apply(&store, empty).await.unwrap_err();
    assert!(rejected.contains("zero chunks"));
    assert!(store.get_subject("seed-empty").await.unwrap().is_none());

    let prepared = api::seed::prepare_file(&api::seed::fixture_path()).expect("fixture");
    let first = api::seed::apply(&store, prepared).await.expect("seed");
    assert_eq!(first.profiles, 1);
    assert_eq!(first.subjects, 1);
    assert_eq!(first.sources, 1);
    assert_eq!(first.questions, 4);

    let subject = store
        .get_subject(api::seed::SUBJECT_ID)
        .await
        .unwrap()
        .expect("subject");
    assert_eq!(subject.id, api::seed::SUBJECT_ID);
    let source = store
        .get_source(api::seed::SOURCE_ID)
        .await
        .unwrap()
        .expect("source");
    assert_eq!(source.status, "ready");
    assert_eq!(source.kind, "notes");
    assert_eq!(source.file_name, "sample.md");
    assert!(source.needs_reembed);

    for n in 1..=4 {
        let question = store
            .get_question(&format!("seed-question-{n}"))
            .await
            .unwrap()
            .expect("question");
        assert_eq!(question.status, "active");
        assert!(!question.is_gold);
        let citation: study_core::Citation =
            serde_json::from_value(question.citations.clone()).unwrap();
        match citation {
            study_core::Citation::Notes { chunk_ids } => {
                assert!(!chunk_ids.is_empty());
                for id in chunk_ids {
                    assert!(store.get_chunk(&id).await.unwrap().is_some(), "{id}");
                }
            }
            study_core::Citation::Online { .. } => panic!("seed citations are notes"),
        }
    }
    assert!(store.list_outbox().await.unwrap().is_empty());

    let again = api::seed::prepare_file(&api::seed::fixture_path()).expect("fixture");
    let second = api::seed::apply(&store, again).await.expect("rerun");
    assert_eq!(second.subjects, 0);
    assert_eq!(second.questions, 0);
    let listed = store.list_subjects().await.unwrap();
    assert_eq!(listed.len(), 1);
}
