use std::path::Path;

use ai::{build_provider, ProviderConfig, ProviderKind};
use storage::{
    AiProviderRepository, AiProviderSecret, ChunkRepository, NewChunkRow, NewTopicRow,
    QuestionRepository, SettingRepository, SourceRepository, Store,
};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::state::AppState;

static EMBEDDING_REQUESTS: Semaphore = Semaphore::const_new(2);

pub fn spawn_ingest(state: AppState, source_id: String, bytes: Vec<u8>, file_name: String) {
    let user_id = storage::tenant_user_id();
    tokio::spawn(async move {
        if !crate::flags::enabled(&state, "jobs").await {
            let state = state.clone();
            let source_id = source_id.clone();
            storage::with_tenant_user(user_id, async move {
                if let Err(err) = run_ingest(state, &source_id, &bytes, &file_name, None, "upload").await {
                    tracing::error!(source_id = %source_id, error = %err, "ingest job failed");
                }
            })
            .await;
            return;
        }
        let job = match state
            .store
            .insert_job(user_id.clone(), "ingest", "sources", &source_id)
            .await
        {
            Ok(job) => job,
            Err(err) => {
                tracing::error!(source_id = %source_id, error = %err, "ingest job insert failed");
                storage::with_tenant_user(user_id, async move {
                    if let Err(err) = run_ingest(state, &source_id, &bytes, &file_name, None, "upload").await {
                        tracing::error!(source_id = %source_id, error = %err, "ingest job failed");
                    }
                })
                .await;
                return;
            }
        };
        let job_id = job.id.clone();
        let _ = state.store.update_job(&job_id, "running", 0, None, false).await;
        let work_state = state.clone();
        let work_source = source_id.clone();
        let work_job = job_id.clone();
        let joined = tokio::spawn(storage::with_tenant_user(user_id, async move {
            run_ingest(work_state, &work_source, &bytes, &file_name, Some(&work_job), "upload").await
        }));
        match joined.await {
            Ok(Ok(())) => {}
            Ok(Err(err)) if err == "cancelled" => {
                let _ = state
                    .store
                    .update_job(&job_id, "cancelled", 0, Some("cancelled".into()), true)
                    .await;
            }
            Ok(Err(err)) => {
                tracing::error!(source_id = %source_id, error = %err, "ingest job failed");
                let _ = state
                    .store
                    .update_job(&job_id, "failed", 0, Some(err), true)
                    .await;
            }
            Err(_) => {
                tracing::error!(source_id = %source_id, "ingest job panicked");
                let _ = state
                    .store
                    .update_job(&job_id, "failed", 0, Some("ingest failed".into()), true)
                    .await;
                let _ = state
                    .store
                    .update_source_status(&source_id, "failed", 0, Some("ingest failed".into()))
                    .await;
            }
        }
    });
}

pub fn spawn_reembed(state: AppState, source_id: String) {
    let user_id = storage::tenant_user_id();
    tokio::spawn(async move {
        if !crate::flags::enabled(&state, "jobs").await {
            storage::with_tenant_user(user_id, async move {
                if let Err(err) = run_reembed(&state.store, &source_id, None).await {
                    tracing::error!(source_id = %source_id, error = %err, "reembed job failed");
                }
            })
            .await;
            return;
        }
        let job = match state
            .store
            .insert_job(user_id.clone(), "reembed", "sources", &source_id)
            .await
        {
            Ok(job) => job,
            Err(err) => {
                tracing::error!(source_id = %source_id, error = %err, "reembed job insert failed");
                storage::with_tenant_user(user_id, async move {
                    if let Err(err) = run_reembed(&state.store, &source_id, None).await {
                        tracing::error!(source_id = %source_id, error = %err, "reembed job failed");
                    }
                })
                .await;
                return;
            }
        };
        let job_id = job.id.clone();
        let _ = state.store.update_job(&job_id, "running", 0, None, false).await;
        let store = state.store.clone();
        let work_source = source_id.clone();
        let work_job = job_id.clone();
        let joined = tokio::spawn(storage::with_tenant_user(user_id, async move {
            run_reembed(&store, &work_source, Some(&work_job)).await
        }));
        match joined.await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                tracing::error!(source_id = %source_id, error = %err, "reembed job failed");
                let _ = state
                    .store
                    .update_job(&job_id, "failed", 0, Some(err), true)
                    .await;
            }
            Err(_) => {
                tracing::error!(source_id = %source_id, "reembed job panicked");
                let _ = state
                    .store
                    .update_job(&job_id, "failed", 0, Some("reembed failed".into()), true)
                    .await;
            }
        }
    });
}

async fn mirror_job(
    store: &Store,
    job_id: Option<&str>,
    source_status: &str,
    progress: i32,
    error: Option<String>,
) {
    let Some(id) = job_id else {
        return;
    };
    let (status, finished) = match source_status {
        "failed" => ("failed", true),
        "ready" => ("succeeded", true),
        _ => ("running", false),
    };
    if let Err(err) = store.update_job(id, status, progress, error, finished).await {
        tracing::error!(job_id = %id, error = %err, "job progress write failed");
    }
}

const STAGE_ORDER: [&str; 5] = ["upload", "read", "sections", "index", "questions"];

fn stage_index(name: &str) -> usize {
    STAGE_ORDER.iter().position(|item| *item == name).unwrap_or(0)
}

pub fn spawn_resume(state: AppState, source_id: String, file_name: String, start_at: String) {
    let user_id = storage::tenant_user_id();
    tokio::spawn(async move {
        let path = state
            .files_dir
            .join(&source_id)
            .join(sanitize_file_name(&file_name));
        let bytes = tokio::fs::read(&path).await.unwrap_or_default();
        storage::with_tenant_user(user_id, async move {
            if let Err(err) = run_ingest(state, &source_id, &bytes, &file_name, None, &start_at).await {
                tracing::error!(source_id = %source_id, error = %err, "ingest retry failed");
            }
        })
        .await;
    });
}

async fn run_ingest(
    state: AppState,
    source_id: &str,
    bytes: &[u8],
    file_name: &str,
    job_id: Option<&str>,
    start_at: &str,
) -> Result<(), String> {
    let store = &state.store;
    let stages_on = crate::flags::enabled(&state, "ingest_stages").await;
    if stages_on {
        store
            .ensure_source_stages(source_id)
            .await
            .map_err(|e| e.to_string())?;
    }
    let start = stage_index(start_at);
    let _ = store
        .update_source_status(source_id, "processing", 5, None)
        .await
        .map_err(|e| e.to_string())?;
    mirror_job(store, job_id, "processing", 5, None).await;

    if start <= stage_index("upload") {
        begin_stage(&state, source_id, "upload").await?;
        if let Err(err) = persist_file(&state.files_dir, source_id, file_name, bytes).await {
            fail_stage(&state, source_id, "upload", &err, job_id).await;
            return Err(err);
        }
        finish_stage(&state, source_id, "upload").await;
    }

    let _ = store
        .update_source_status(source_id, "processing", 20, None)
        .await
        .map_err(|e| e.to_string())?;
    mirror_job(store, job_id, "processing", 20, None).await;

    begin_stage(&state, source_id, "read").await?;
    let (generate, ocr) = if stages_on {
        store.source_options(source_id).await.unwrap_or((false, false))
    } else {
        (false, false)
    };
    let saved = state
        .files_dir
        .join(source_id)
        .join(sanitize_file_name(file_name));
    let read_started = std::time::Instant::now();
    let pipeline = match parse_source(bytes, file_name, stages_on, ocr, &saved).await {
        Ok(result) => result,
        Err(err) => {
            fail_stage(&state, source_id, "read", &err, job_id).await;
            return Err(err);
        }
    };
    tracing::info!(
        source_id,
        elapsed_ms = read_started.elapsed().as_millis(),
        topics = pipeline.topics.len(),
        chunks = pipeline.chunks.len(),
        "document parsing and chunking complete"
    );
    finish_stage(&state, source_id, "read").await;

    let _ = store
        .update_source_status(source_id, "processing", 50, None)
        .await
        .map_err(|e| e.to_string())?;
    mirror_job(store, job_id, "processing", 50, None).await;

    begin_stage(&state, source_id, "sections").await?;
    let write_started = std::time::Instant::now();

    let topics: Vec<NewTopicRow> = pipeline
        .topics
        .iter()
        .enumerate()
        .map(|(position, (title, parent, is_core))| NewTopicRow {
            title: title.clone(),
            parent_temp_index: *parent,
            position: position as i32,
            is_core: *is_core,
        })
        .collect();
    let chunks: Vec<NewChunkRow> = pipeline
        .chunks
        .iter()
        .map(|chunk| NewChunkRow {
            topic_temp_index: chunk.topic_index,
            position: chunk.position,
            text: chunk.text.clone(),
            token_count: chunk.token_count,
            page_ref: chunk.page_ref.clone(),
        })
        .collect();

    if let Err(err) = store
        .replace_source_content(source_id, &topics, &chunks)
        .await
        .map_err(|e| e.to_string())
    {
        fail_stage(&state, source_id, "sections", &err, job_id).await;
        return Err(err);
    }
    if crate::flags::enabled(&state, "source_metadata").await {
        if let Err(err) = store
            .set_source_document_meta(
                source_id,
                pipeline.metadata.page_count,
                pipeline.metadata.author,
            )
            .await
            .map_err(|e| e.to_string())
        {
            fail_stage(&state, source_id, "sections", &err, job_id).await;
            return Err(err);
        }
    }
    finish_stage(&state, source_id, "sections").await;
    tracing::info!(
        source_id,
        elapsed_ms = write_started.elapsed().as_millis(),
        "document content storage complete"
    );

    let _ = pipeline.title;

    let _ = store
        .update_source_status(source_id, "processing", 75, None)
        .await
        .map_err(|e| e.to_string())?;
    mirror_job(store, job_id, "processing", 75, None).await;

    begin_stage(&state, source_id, "index").await?;
    if let Err(err) = embed_source(store, source_id, job_id).await {
        fail_stage(&state, source_id, "index", &err, job_id).await;
        return Err(err);
    }
    finish_stage(&state, source_id, "index").await;

    if stages_on && !generate {
        let _ = store
            .set_source_stage(source_id, "questions", "skipped", None)
            .await;
    } else if stages_on {
        begin_stage(&state, source_id, "questions").await?;
        if let Err(err) = generate_questions(&state, source_id).await {
            fail_stage(&state, source_id, "questions", &err, job_id).await;
            return Err(err);
        }
        finish_stage(&state, source_id, "questions").await;
    }

    let _ = store
        .update_source_status(source_id, "ready", 100, None)
        .await
        .map_err(|e| e.to_string())?;
    mirror_job(store, job_id, "ready", 100, None).await;
    if let Ok(Some(source)) = store.get_source(source_id).await {
        crate::outbox::emit(
            &state,
            study_core::EVENT_SOURCE_INGESTED,
            serde_json::json!({
                "source_id": source.id,
                "subject_id": source.subject_id,
            }),
        )
        .await;
    }
    let _ = store.set_needs_reembed(source_id, false).await;

    tracing::info!(source_id = %source_id, chunks = chunks.len(), "ingest complete");
    Ok(())
}

async fn run_reembed(store: &Store, source_id: &str, job_id: Option<&str>) -> Result<(), String> {
    let _ = store
        .update_source_status(source_id, "processing", 10, None)
        .await
        .map_err(|e| e.to_string())?;
    mirror_job(store, job_id, "processing", 10, None).await;
    if let Err(err) = embed_source(store, source_id, job_id).await {
        let _ = store
            .update_source_status(source_id, "failed", 0, Some(err.clone()))
            .await;
        mirror_job(store, job_id, "failed", 0, Some(err.clone())).await;
        return Err(err);
    }
    let _ = store
        .update_source_status(source_id, "ready", 100, None)
        .await
        .map_err(|e| e.to_string())?;
    mirror_job(store, job_id, "ready", 100, None).await;
    let _ = store.set_needs_reembed(source_id, false).await;
    Ok(())
}

async fn begin_stage(state: &AppState, source_id: &str, name: &str) -> Result<(), String> {
    if !crate::flags::enabled(state, "ingest_stages").await {
        return Ok(());
    }
    let hooked = state
        .ingest_cancel_stage
        .lock()
        .ok()
        .and_then(|guard| guard.clone());
    if hooked.as_deref() == Some(name) {
        let _ = state.store.request_source_cancel(source_id).await;
    }
    if state
        .store
        .source_cancel_requested(source_id)
        .await
        .unwrap_or(false)
    {
        let _ = state
            .store
            .set_source_stage(source_id, name, "failed", Some("cancelled".into()))
            .await;
        let _ = state
            .store
            .update_source_status(source_id, "failed", 0, Some("cancelled".into()))
            .await;
        return Err("cancelled".into());
    }
    state
        .store
        .set_source_stage(source_id, name, "running", None)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

async fn finish_stage(state: &AppState, source_id: &str, name: &str) {
    if crate::flags::enabled(state, "ingest_stages").await {
        let _ = state
            .store
            .set_source_stage(source_id, name, "succeeded", None)
            .await;
    }
}

async fn fail_stage(state: &AppState, source_id: &str, name: &str, message: &str, job_id: Option<&str>) {
    if crate::flags::enabled(state, "ingest_stages").await {
        let _ = state
            .store
            .set_source_stage(source_id, name, "failed", Some(message.to_owned()))
            .await;
    }
    let _ = state
        .store
        .update_source_status(source_id, "failed", 0, Some(message.to_owned()))
        .await;
    mirror_job(&state.store, job_id, "failed", 0, Some(message.to_owned())).await;
}

async fn parse_source(
    bytes: &[u8],
    file_name: &str,
    stages: bool,
    ocr: bool,
    saved: &Path,
) -> Result<ingest::PipelineResult, String> {
    let bytes_owned = bytes.to_vec();
    let file_name_owned = file_name.to_owned();
    let parsed = tokio::task::spawn_blocking(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if stages {
                ingest::run_pipeline_stages(&bytes_owned, &file_name_owned)
            } else {
                ingest::run_pipeline(&bytes_owned, &file_name_owned)
            }
        }))
        .unwrap_or_else(|_| {
            Err(ingest::IngestError::Parse(
                "document parsing crashed".into(),
            ))
        })
    })
    .await
    .map_err(|_| "ingest parse task failed".to_string())?;

    match parsed {
        Ok(result) => Ok(result),
        Err(err) => {
            let message = err.to_string();
            let image = is_image(file_name);
            let empty = message.contains("no extractable text") || message == "empty document";
            if stages && ocr && (image || empty) {
                let text = ingest::run_ocr(saved)?;
                return ingest::run_pipeline(text.as_bytes(), "ocr.txt").map_err(|e| e.to_string());
            }
            if stages && image {
                return Err("unsupported type".into());
            }
            Err(message)
        }
    }
}

fn is_image(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg")
}

async fn generate_questions(state: &AppState, source_id: &str) -> Result<(), String> {
    let source = state
        .store
        .get_source(source_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "source missing".to_string())?;
    let chunks = state
        .store
        .list_chunks(source_id, None)
        .await
        .map_err(|e| e.to_string())?;
    let (provider, label, _) = crate::services::load_chat_provider(state)
        .await
        .map_err(|_| "generate failed".to_string())?;
    let request = questions::GenerateRequest {
        subject_id: source.subject_id,
        grounding: study_core::GroundingMode::Notes,
        burst_size: 4,
        mix: study_core::CognitiveMix::default(),
        chunks: chunks
            .into_iter()
            .map(|chunk| questions::ChunkContext {
                id: chunk.id,
                text: chunk.text,
                topic_id: chunk.topic_id,
                source_id: chunk.source_id,
                is_core_topic: false,
            })
            .collect(),
        topic_query: None,
        existing_stems: Vec::new(),
        dedupe_threshold: 0.9,
        provider_label: label,
        propose_gold_for_core: false,
        include_mcq: true,
        include_written: true,
    };
    let generated = questions::generate_burst(provider, None, request)
        .await
        .map_err(|e| e.to_string())?;
    for question in generated.questions {
        state
            .store
            .create_question(question)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

async fn persist_file(
    files_dir: &Path,
    source_id: &str,
    file_name: &str,
    bytes: &[u8],
) -> Result<(), String> {
    let dir = files_dir.join(source_id);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("could not create upload directory: {e}"))?;
    let path = dir.join(sanitize_file_name(file_name));
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|e| format!("could not write upload: {e}"))?;
    Ok(())
}

fn sanitize_file_name(name: &str) -> String {
    let base = std::path::Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("upload.bin");
    base.chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect()
}

pub async fn resolve_provider(store: &Store) -> Result<(ProviderConfig, String), String> {
    let settings = store.list_settings().await.map_err(|e| e.to_string())?;
    let default_id = settings
        .iter()
        .find(|s| s.key == "default_ai_provider_id")
        .map(|s| s.value.clone());

    let secret = if let Some(id) = default_id {
        store
            .get_provider_secret(&id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "default AI provider missing".to_string())?
    } else {
        // Prefer mock when present, else first provider.
        let providers = store.list_providers().await.map_err(|e| e.to_string())?;
        let chosen = providers
            .iter()
            .find(|p| p.kind == "mock")
            .or_else(|| providers.first())
            .ok_or_else(|| "no AI provider configured".to_string())?;
        store
            .get_provider_secret(&chosen.id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "AI provider missing".to_string())?
    };

    Ok(secret_to_config(secret))
}

fn secret_to_config(secret: AiProviderSecret) -> (ProviderConfig, String) {
    let kind = match secret.kind.as_str() {
        "ollama" => ProviderKind::Ollama,
        "openai_compatible" => ProviderKind::OpenAiCompatible,
        _ => ProviderKind::Mock,
    };
    let provider_model = format!("{}:{}", secret.kind, secret.embedding_model);
    (
        ProviderConfig {
            id: secret.id,
            name: secret.name,
            kind,
            base_url: secret.base_url,
            api_key: secret.api_key,
            chat_model: secret.chat_model,
            embedding_model: secret.embedding_model,
            embedding_dimensions: secret.embedding_dimensions.max(1) as usize,
        },
        provider_model,
    )
}

async fn embed_source(store: &Store, source_id: &str, job_id: Option<&str>) -> Result<(), String> {
    let (config, provider_model) = resolve_provider(store).await?;
    let provider = build_provider(&config).map_err(|e| e.to_string())?;
    let chunks = store
        .list_chunks_for_embed(source_id)
        .await
        .map_err(|e| e.to_string())?;
    if chunks.is_empty() {
        return Ok(());
    }
    const BATCH: usize = 32;
    let started = std::time::Instant::now();
    let mut batches = chunks.chunks(BATCH);
    let mut pending = JoinSet::new();
    let mut completed = 0;
    let mut dimensions = None;
    loop {
        while pending.len() < 2 {
            let Some(batch) = batches.next() else {
                break;
            };
            let texts: Vec<String> = batch.iter().map(|c| c.text.clone()).collect();
            let ids: Vec<String> = batch.iter().map(|c| c.id.clone()).collect();
            let provider = provider.clone();
            pending.spawn(async move {
                let _permit = EMBEDDING_REQUESTS.acquire().await.map_err(|e| e.to_string())?;
                let vectors = provider.embed(&texts).await.map_err(|e| e.to_string())?;
                Ok::<_, String>((ids, vectors))
            });
        }
        let Some(result) = pending.join_next().await else {
            break;
        };
        let (ids, vectors) = result.map_err(|e| format!("embedding task failed: {e}"))??;
        if vectors.len() != ids.len() {
            return Err(format!(
                "embedding provider returned {} vectors for {} chunks",
                vectors.len(), ids.len()
            ));
        }
        let expected = *dimensions.get_or_insert_with(|| vectors[0].len());
        if expected == 0 || vectors.iter().any(|vector| {
            vector.len() != expected || vector.iter().any(|value| !value.is_finite())
        }) {
            return Err("embedding provider returned invalid or inconsistent vectors".into());
        }
        let count = ids.len();
        let records: Vec<_> = ids.into_iter().zip(vectors).collect();
        store
            .upsert_vectors(&provider_model, &records)
            .await
            .map_err(|e| e.to_string())?;
        completed += count;
        let progress = 75 + (completed * 20 / chunks.len()) as i32;
        store
            .update_source_status(source_id, "processing", progress, None)
            .await
            .map_err(|e| e.to_string())?;
        mirror_job(store, job_id, "processing", progress, None).await;
    }
    tracing::info!(
        source_id, chunks = completed, elapsed_ms = started.elapsed().as_millis(),
        "embedding complete"
    );
    Ok(())
}
