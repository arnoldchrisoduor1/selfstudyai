use std::path::{Path, PathBuf};

use storage::{LocalSeed, NewChunkRow, NewTopicRow, SeedCounts, Store};
use study_core::NewQuestion;

pub const REFUSED: &str = "seed refused in production";
pub const PROFILE_ID: &str = "seed-profile";
pub const SUBJECT_ID: &str = "seed-subject";
pub const SOURCE_ID: &str = "seed-source";

pub fn refuse_if_production(app_env: &str) -> Result<(), &'static str> {
    if app_env == "production" {
        Err(REFUSED)
    } else {
        Ok(())
    }
}

pub fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ingest/tests/fixtures/sample.md")
}

pub fn prepare_file(path: &Path) -> Result<LocalSeed, String> {
    let bytes = std::fs::read(path).map_err(|_| "seed fixture missing".to_owned())?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("sample.md");
    prepare(&bytes, file_name)
}

pub fn prepare(bytes: &[u8], file_name: &str) -> Result<LocalSeed, String> {
    let pipeline = ingest::run_pipeline(bytes, file_name).map_err(|err| err.to_string())?;
    if pipeline.chunks.is_empty() {
        return Err("seed pipeline returned zero chunks".into());
    }
    let chunks: Vec<(String, NewChunkRow)> = pipeline
        .chunks
        .iter()
        .map(|chunk| {
            (
                study_core::new_id(),
                NewChunkRow {
                    topic_temp_index: chunk.topic_index,
                    position: chunk.position,
                    text: chunk.text.clone(),
                    token_count: chunk.token_count,
                    page_ref: chunk.page_ref.clone(),
                },
            )
        })
        .collect();
    let cite = chunks[0].0.clone();
    let topics: Vec<NewTopicRow> = pipeline
        .topics
        .iter()
        .enumerate()
        .map(|(position, row)| NewTopicRow {
            title: row.title.clone(),
            parent_temp_index: row.parent_index,
            position: position as i32,
            is_core: row.is_core,
            role: row.role,
            include_in_study: row.include_in_study,
        })
        .collect();
    let headings: Vec<String> = pipeline
        .topics
        .iter()
        .map(|row| row.title.clone())
        .collect();
    let questions = demo_questions(&headings, &cite)?;
    Ok(LocalSeed {
        profile_id: PROFILE_ID.into(),
        profile_name: "Seed".into(),
        subject_id: SUBJECT_ID.into(),
        subject_name: pipeline.title.clone(),
        source_id: SOURCE_ID.into(),
        source_title: pipeline.title,
        file_name: file_name.to_owned(),
        content_hash: ingest::content_hash(bytes),
        topics,
        chunks,
        questions,
    })
}

pub fn tutor_rivers() -> Vec<String> {
    (0..8)
        .map(|i| {
            format!(
                "River passage {i} covers a distinct fact about current, banks, sediment, and maps. Fact {i} is unique so each check stem stays different."
            )
        })
        .collect()
}

pub fn tutor_gate() -> Vec<String> {
    vec![
        "Gate passage one states that a watershed collects water before it reaches the channel.".into(),
        "Gate passage two states that a floodplain stores water beside the main channel.".into(),
    ]
}

/// Adds the short tutor topics onto the seeded source when they are missing.
/// Safe to run again: an existing title is left in place.
pub async fn ensure_tutor_topics(store: &Store) -> Result<u32, String> {
    let mut created = 0;
    if store
        .ensure_named_topic(SOURCE_ID, "Tutor rivers", &tutor_rivers())
        .await
        .map_err(|err| err.to_string())?
    {
        created += 1;
    }
    if store
        .ensure_named_topic(SOURCE_ID, "Tutor gate", &tutor_gate())
        .await
        .map_err(|err| err.to_string())?
    {
        created += 1;
    }
    Ok(created)
}

pub async fn apply(store: &Store, seed: LocalSeed) -> Result<SeedCounts, String> {
    store
        .apply_local_seed(seed)
        .await
        .map_err(|err| err.to_string())
}

fn demo_questions(headings: &[String], chunk_id: &str) -> Result<Vec<(String, NewQuestion)>, String> {
    let first = headings.first().cloned().unwrap_or_else(|| "Introduction".into());
    let second = headings.get(1).cloned().unwrap_or_else(|| first.clone());
    let citations = serde_json::json!({ "type": "notes", "chunk_ids": [chunk_id] });
    let specs = [
        ("seed-question-1", "mcq", "recall", first.clone(), true),
        ("seed-question-2", "mcq", "apply", second.clone(), true),
        ("seed-question-3", "written", "recall", first, false),
        ("seed-question-4", "written", "apply", second, false),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for (id, kind, level, heading, mcq) in specs {
        let stem = format!("From {heading}");
        let question = if mcq {
            NewQuestion {
                subject_id: SUBJECT_ID.into(),
                source_id: Some(SOURCE_ID.into()),
                topic_id: None,
                kind: kind.into(),
                cognitive_level: level.into(),
                stem,
                options: Some(serde_json::json!(["notes", "quizzes"])),
                correct_option: Some("notes".into()),
                model_answer: None,
                explanation: None,
                grounding: "notes".into(),
                citations: citations.clone(),
                is_gold: false,
                gold_status: "none".into(),
                status: "active".into(),
                generated_by: None,
                prompt_version: None,
            }
        } else {
            NewQuestion {
                subject_id: SUBJECT_ID.into(),
                source_id: Some(SOURCE_ID.into()),
                topic_id: None,
                kind: kind.into(),
                cognitive_level: level.into(),
                stem,
                options: None,
                correct_option: None,
                model_answer: Some(heading),
                explanation: None,
                grounding: "notes".into(),
                citations: citations.clone(),
                is_gold: false,
                gold_status: "none".into(),
                status: "active".into(),
                generated_by: None,
                prompt_version: None,
            }
        };
        let question = question
            .normalized()
            .map_err(|err| err.to_owned())?;
        out.push((id.to_owned(), question));
    }
    Ok(out)
}
