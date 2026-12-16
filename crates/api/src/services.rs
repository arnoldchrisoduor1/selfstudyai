use std::sync::Arc;

use ai::{build_provider, ChatMessage, CloudProvider, Provider};
use questions::{
    generate_burst, grade_from_ai_json, grade_mcq, grade_written_overlap, grading_system_prompt,
    grading_user_prompt, strip_answer_fields, ChunkContext, GenerateRequest, HttpWebSearchProvider,
    MockWebSearchProvider, WebSearchProvider,
};
use serde::Serialize;
use storage::{
    AttemptRepository, ChunkRepository, CreditsRepository, ExperienceRepository,
    LearningSettingsRepository,
    NewAttemptRow, NewUsageEvent, QuestionRepository, QuestionSettingsRepository, Store,
    StudySessionRepository, SubjectRepository, TopicRepository, UsageEventRepository,
    WebSearchProviderRepository,
};
use study_core::{
    new_id, Attempt, GroundingMode, NewStudySession, Question, QuestionFilter, QuestionKind, QuestionPublic,
    QuestionSettings, SessionItemKind, SessionScope, StudySession, SETTING_DEDUPE_THRESHOLD,
    SETTING_WEB_SEARCH_PROVIDER,
};

use crate::error::ApiError;
use crate::jobs::resolve_provider;
use crate::middleware::auth::AuthUser;
use crate::routes::credits::ensure_cloud_spend;
use crate::learning_services::{attach_review_burst, record_learning_outcome};
use crate::state::AppState;
use study_core::StudyMode;

#[derive(Debug, Serialize)]
pub struct BurstResponse {
    pub session: StudySession,
    pub burst_index: i32,
    pub questions: Vec<QuestionPublic>,
    pub answered_ids: Vec<String>,
    pub partial_error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AnswerResponse {
    pub attempt: Attempt,
    pub question: Question,
    pub low_confidence: bool,
}

pub async fn create_or_resume_session(
    state: &AppState,
    input: NewStudySession,
    resume_id: Option<String>,
) -> Result<StudySession, ApiError> {
    if let Some(id) = resume_id {
        return state
            .store
            .get_session(&id)
            .await?
            .ok_or(ApiError::NotFound);
    }
    let mode = input.mode.clone().unwrap_or_else(|| "practice".into());
    let fsrs = crate::flags::enabled(state, "fsrs_model").await;
    let cap = if fsrs && mode == "review_due" { 500 } else { 20 };
    let input = input
        .normalized_capped(cap)
        .map_err(ApiError::Invalid)?;
    crate::phase3::validate_question_ids(state, &input.subject_id, &input.scope.question_ids).await?;
    let settings = state.store.get_question_settings().await?;
    let burst_size = input.burst_size.unwrap_or(settings.default_burst_size);
    let session = state.store.create_session(input, burst_size).await?;
    Ok(session)
}

pub async fn fetch_burst(
    state: &AppState,
    session_id: &str,
    cloud_user: Option<&AuthUser>,
) -> Result<BurstResponse, ApiError> {
    let session = state
        .store
        .get_session(session_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if session.ended_at.is_some() {
        return Err(ApiError::Invalid("session already ended"));
    }

    let linked = state.store.list_session_questions(session_id).await?;
    let attempts = state.store.list_attempts_for_session(session_id).await?;
    let answered: Vec<String> = attempts.iter().map(|a| a.question_id.clone()).collect();

    let max_burst = state.store.max_burst_index(session_id).await?;
    let current_burst = if max_burst < 0 {
        0
    } else {
        let current_links: Vec<_> = linked
            .iter()
            .filter(|l| l.burst_index == max_burst)
            .collect();
        let all_answered = current_links
            .iter()
            .all(|l| answered.iter().any(|id| id == &l.question_id));
        if all_answered {
            max_burst + 1
        } else {
            max_burst
        }
    };

    let mut burst_links: Vec<_> = linked
        .iter()
        .filter(|l| l.burst_index == current_burst)
        .cloned()
        .collect();

    let mut partial_error = None;
    if burst_links.is_empty() {
        let lock = state.session_burst_lock(session_id).await;
        let _guard = lock.lock().await;
        // Re-check after lock — Strict Mode may double-fetch.
        let linked_again = state.store.list_session_questions(session_id).await?;
        burst_links = linked_again
            .into_iter()
            .filter(|l| l.burst_index == current_burst)
            .collect();
        if burst_links.is_empty() {
            let mode = StudyMode::parse(session.mode.trim()).unwrap_or(StudyMode::Practice);
            let generated = if matches!(mode, StudyMode::ReviewDue | StudyMode::Mixed) {
                let links = attach_review_burst(state, &session, current_burst).await?;
                (links, None)
            } else {
                generate_and_attach(state, &session, current_burst, cloud_user).await?
            };
            partial_error = generated.1;
            burst_links = generated.0;
        }
    }

    // Prefetch next burst in background once current exists.
    if !burst_links.is_empty() {
        let next = current_burst + 1;
        let has_next = linked.iter().any(|l| l.burst_index == next);
        if !has_next {
            spawn_pregenerate(state.clone(), session.clone(), next);
        }
    }

    let mut questions = Vec::new();
    for link in &burst_links {
        if let Some(q) = state.store.get_question(&link.question_id).await? {
            questions.push(strip_answer_fields(&q));
        }
    }

    Ok(BurstResponse {
        session,
        burst_index: current_burst,
        questions,
        answered_ids: answered,
        partial_error,
    })
}

fn spawn_pregenerate(state: AppState, session: StudySession, burst_index: i32) {
    let user_id = storage::tenant_user_id();
    tokio::spawn(async move {
        storage::with_tenant_user(user_id, async move {
            if let Err(err) = generate_and_attach(&state, &session, burst_index, None).await {
                tracing::warn!(
                    session_id = %session.id,
                    burst_index,
                    error = %err_to_string(&err),
                    "burst pregeneration failed"
                );
            }
        })
        .await;
    });
}

fn err_to_string(err: &ApiError) -> String {
    match err {
        ApiError::Invalid(m) => (*m).to_owned(),
        ApiError::InvalidOwned(m) => m.clone(),
        ApiError::PayloadTooLarge(m) => m.clone(),
        ApiError::Upstream(m) => m.clone(),
        ApiError::NotFound => "not_found".into(),
        ApiError::Unauthorized => "unauthorized".into(),
        ApiError::Conflict => "conflict".into(),
        ApiError::PaymentRequired(m) => (*m).to_owned(),
        ApiError::Storage(e) => e.to_string(),
    }
}

async fn generate_and_attach(
    state: &AppState,
    session: &StudySession,
    burst_index: i32,
    cloud_user: Option<&AuthUser>,
) -> Result<(Vec<storage::SessionQuestion>, Option<String>), ApiError> {
    // Another task may have filled this burst already.
    let existing = state.store.list_session_questions(&session.id).await?;
    let already: Vec<_> = existing
        .into_iter()
        .filter(|l| l.burst_index == burst_index)
        .collect();
    if !already.is_empty() {
        return Ok((already, None));
    }
    if let Some(mut ids) = crate::phase3::burst_question_ids(state, &session.scope, &session.subject_id).await? {
        ids.truncate(session.burst_size.max(1) as usize);
        if ids.is_empty() {
            return Ok((Vec::new(), None));
        }
        let links = state
            .store
            .add_session_questions(&session.id, &ids, burst_index, Some(SessionItemKind::New.as_str()))
            .await?;
        return Ok((links, None));
    }

    // Do not short-circuit to the existing question bank here. "Generate and start"
    // must call the model for novel stems; bank reuse made every session repeat the
    // first N active questions once quiz_sessions was on.

    let settings = state.store.get_question_settings().await?;
    let grounding = GroundingMode::parse(&session.grounding_mode)
        .map_err(ApiError::Invalid)?;
    let scope: SessionScope = serde_json::from_value(session.scope.clone())
        .map_err(|_| ApiError::Invalid("invalid session scope"))?;

    let (provider, provider_label, chat_model, cloud_reservation) =
        if crate::flags::enabled(state, "inference_mode").await {
            crate::phase4::resolve_mode_provider(state, cloud_user).await?
        } else {
            load_generation_provider(state, cloud_user, session.burst_size).await?
        };

    let web = load_web_search(&state.store).await?;

    let user = storage::tenant_user_id();
    let seen_hashes = state.store.list_seen_hashes(&user, &session.subject_id).await?;
    let focus_concepts = crate::experience::shaky_labels(state, &user, &session.subject_id, &scope.topic_ids).await;

    let mut chunks = load_chunk_contexts(&state.store, &session.subject_id, &scope).await?;
    if grounding == GroundingMode::Notes {
        chunks.extend(load_exercise_chunks(&state.store, &session.subject_id, &scope).await?);
    }
    // Subject name drives online expert mode (and optional web orientation).
    let subject_name = state
        .store
        .get_subject(&session.subject_id)
        .await?
        .map(|s| s.name)
        .unwrap_or_default();
    let topic_query = if !subject_name.trim().is_empty() {
        Some(subject_name.trim().to_owned())
    } else {
        scope.topic_ids.first().cloned()
    };

    // Prefer subject-wide stems so online follow-ups / trivia see prior asks.
    let existing_stems = {
        let topic_id_for_stems = scope
            .topic_ids
            .first()
            .cloned()
            .or_else(|| chunks.first().map(|c| c.topic_id.clone()));
        if grounding == GroundingMode::Online || topic_id_for_stems.is_none() {
            state
                .store
                .list_questions(QuestionFilter {
                    subject_id: Some(session.subject_id.clone()),
                    source_id: None,
                    topic_id: None,
                    kind: None,
                    cognitive_level: None,
                    gold: None,
                    gold_status: None,
                    grounding: None,
                    status: Some("active".into()),
                })
                .await?
                .into_iter()
                .take(40)
                .map(|q| (q.id, q.stem))
                .collect()
        } else if let Some(topic_id) = topic_id_for_stems {
            state.store.list_stems_for_topic(&topic_id).await?
        } else {
            Vec::new()
        }
    };

    let dedupe = dedupe_threshold(&state.store).await?;
    let kinds = crate::phase4::scope_kinds(&session.scope);
    let mix = if let Some(pct) = session
        .scope
        .get("application_pct")
        .and_then(|value| value.as_u64())
    {
        let apply = pct.min(50) as u8;
        let rest = 100u8.saturating_sub(apply);
        let half = rest / 2;
        study_core::CognitiveMix {
            recall: half,
            understand: rest - half,
            apply,
            analyze: 0,
        }
    } else {
        settings.cognitive_mix
    };
    const MAX_UNSEEN_ATTEMPTS: usize = 3;
    let mut attempt = 0usize;
    let burst_result = loop {
        let attempt_chunks = if attempt == 0 {
            chunks.clone()
        } else {
            let mut next = load_chunk_contexts(&state.store, &session.subject_id, &scope).await?;
            if grounding == GroundingMode::Notes {
                next.extend(load_exercise_chunks(&state.store, &session.subject_id, &scope).await?);
            }
            next
        };
        let outcome = generate_burst(
            provider.clone(),
            web.clone(),
            GenerateRequest {
                subject_id: session.subject_id.clone(),
                grounding,
                burst_size: session.burst_size.max(1) as usize,
                mix: mix.clone(),
                chunks: attempt_chunks,
                topic_query: topic_query.clone(),
                existing_stems: existing_stems.clone(),
                dedupe_threshold: dedupe,
                provider_label: provider_label.clone(),
                propose_gold_for_core: true,
                include_mcq: kinds.mcq,
                include_written: kinds.written,
                seen_hashes: seen_hashes.clone(),
                focus_concepts: focus_concepts.clone(),
                variation_hint: (attempt > 0).then(|| {
                    format!(
                        "Attempt {}: earlier questions were already seen. Cover different sections, sub-topics, and question angles.",
                        attempt + 1
                    )
                }),
            },
        )
        .await;
        match outcome {
            Err(questions::QuestionsError::Generation(message))
                if message.contains("already seen") && attempt + 1 < MAX_UNSEEN_ATTEMPTS =>
            {
                attempt += 1;
            }
            Err(questions::QuestionsError::Generation(message)) if message.contains("already seen") => {
                if let Some(ref reservation_id) = cloud_reservation {
                    let _ = state.store.release_reservation(reservation_id).await;
                }
                return Err(ApiError::Upstream(
                    "No new questions available for this scope: you have seen what can be generated. Try another topic or add material."
                        .into(),
                ));
            }
            other => break other,
        }
    };

    let result = match burst_result {
        Ok(r) => r,
        Err(e) => {
            if let Some(ref reservation_id) = cloud_reservation {
                let _ = state.store.release_reservation(reservation_id).await;
            }
            return Err(e.into());
        }
    };

    if let Some(ref reservation_id) = cloud_reservation {
        let actual = result.questions.len() as i64;
        let reference = format!("session:{}:burst:{}", session.id, burst_index);
        state
            .store
            .settle_reservation(reservation_id, actual, &reference)
            .await?;
    }

    let _ = state
        .store
        .create_usage_event(NewUsageEvent {
            provider: provider_label,
            model: chat_model,
            kind: "generation".into(),
            tokens_in: 0,
            tokens_out: result.questions.len() as i32,
        })
        .await?;

    let seen_topic = scope.topic_ids.first().cloned();
    let mut fresh_hashes = Vec::new();
    for q in &result.questions {
        let options: Option<Vec<String>> = q
            .options
            .as_ref()
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        let (stem_hash, full_hash) = questions::question_hashes(&q.stem, options.as_deref());
        fresh_hashes.push(stem_hash);
        fresh_hashes.push(full_hash);
    }
    state
        .store
        .record_seen_hashes(&user, &session.subject_id, seen_topic.as_deref(), &fresh_hashes)
        .await?;

    let created = state.store.create_questions(result.questions).await?;
    let ids: Vec<String> = created.iter().map(|q| q.id.clone()).collect();
    let links = state
        .store
        .add_session_questions(&session.id, &ids, burst_index, Some("new"))
        .await?;
    Ok((links, result.partial_error))
}

async fn load_chunk_contexts(
    store: &Store,
    subject_id: &str,
    scope: &SessionScope,
) -> Result<Vec<ChunkContext>, ApiError> {
    use storage::SourceRepository;
    let mut out = Vec::new();
    let source_ids = if !scope.source_ids.is_empty() {
        scope.source_ids.clone()
    } else if !scope.topic_ids.is_empty() {
        let mut inferred = Vec::new();
        for topic_id in &scope.topic_ids {
            if let Some(topic) = store.get_topic(topic_id).await? {
                if !inferred.iter().any(|id| id == &topic.source_id) {
                    inferred.push(topic.source_id);
                }
            }
        }
        inferred
    } else {
        store
            .list_sources(Some(subject_id))
            .await?
            .into_iter()
            .map(|s| s.id)
            .collect()
    };

    for source_id in source_ids {
        let topics = store.list_topics(&source_id, false).await?;
        let study_topic_ids: std::collections::HashSet<_> = topics
            .iter()
            .filter(|t| t.include_in_study)
            .map(|t| t.id.as_str())
            .collect();
        let chunks = if scope.topic_ids.is_empty() {
            store.list_chunks(&source_id, None).await?
        } else {
            let mut collected = Vec::new();
            for topic_id in &scope.topic_ids {
                collected.extend(store.list_chunks(&source_id, Some(topic_id)).await?);
            }
            collected
        };
        for chunk in chunks {
            if !study_topic_ids.contains(chunk.topic_id.as_str()) {
                continue;
            }
            let is_core = topics
                .iter()
                .find(|t| t.id == chunk.topic_id)
                .map(|t| t.is_core)
                .unwrap_or(false);
            out.push(ChunkContext {
                id: chunk.id,
                text: chunk.text,
                topic_id: chunk.topic_id,
                source_id: chunk.source_id,
                is_core_topic: is_core,
            });
        }
    }
    // Rotate the window so repeat quizzes on the same scope draw from different passages.
    if out.len() > 12 {
        let offset = (new_id().bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize)))
            % out.len();
        out.rotate_left(offset);
    }
    out.truncate(12);
    Ok(out)
}

/// Up to two chunks from exercise sections so books' own problems can seed fresh questions.
async fn load_exercise_chunks(
    store: &Store,
    subject_id: &str,
    scope: &SessionScope,
) -> Result<Vec<ChunkContext>, ApiError> {
    use storage::SourceRepository;
    let source_ids = if scope.source_ids.is_empty() {
        store
            .list_sources(Some(subject_id))
            .await?
            .into_iter()
            .map(|s| s.id)
            .collect()
    } else {
        scope.source_ids.clone()
    };
    let mut pool = Vec::new();
    for source_id in source_ids {
        let topics = store.list_topics(&source_id, false).await?;
        for topic in topics.iter().filter(|t| t.role.as_str() == "exercises") {
            for chunk in store.list_chunks(&source_id, Some(&topic.id)).await? {
                if chunk.text.split_whitespace().count() < 8 {
                    continue;
                }
                pool.push(ChunkContext {
                    id: chunk.id,
                    text: format!("{}{}", questions::EXERCISE_MARKER, chunk.text),
                    topic_id: chunk.topic_id,
                    source_id: chunk.source_id,
                    is_core_topic: false,
                });
            }
        }
    }
    if pool.is_empty() {
        return Ok(pool);
    }
    let offset = new_id().bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize))
        % pool.len();
    pool.rotate_left(offset);
    pool.truncate(2);
    Ok(pool)
}

pub(crate) async fn load_generation_provider(
    state: &AppState,
    cloud_user: Option<&AuthUser>,
    burst_size: i32,
) -> Result<(Arc<dyn Provider>, String, String, Option<String>), ApiError> {
    if let Some(user) = cloud_user {
        if state.cloud_ai_enabled {
            let estimate = burst_size.max(1) as i64;
            let reservation = ensure_cloud_spend(state, &user.user_id, estimate).await?;
            let provider = match CloudProvider::from_env() {
                Ok(p) => p,
                Err(e) => {
                    let _ = state.store.release_reservation(&reservation).await;
                    return Err(ApiError::Upstream(e.to_string()));
                }
            };
            let model = std::env::var("CLOUD_AI_CHAT_MODEL")
                .unwrap_or_else(|_| "gpt-4o-mini".to_string());
            return Ok((provider, "cloud".into(), model, Some(reservation)));
        }
    }
    let (provider, label, model) = load_chat_provider(state).await?;
    Ok((provider, label, model, None))
}

pub(crate) async fn load_chat_provider(
    state: &AppState,
) -> Result<(Arc<dyn Provider>, String, String), ApiError> {
    let (config, _) = resolve_provider(&state.store)
        .await
        .map_err(ApiError::Upstream)?;
    let kind = match config.kind {
        ai::ProviderKind::Mock => "mock",
        ai::ProviderKind::Ollama => "ollama",
        ai::ProviderKind::OpenAiCompatible => "openai_compatible",
    };
    let label = format!("{kind}:{}", config.chat_model);
    let chat_model = config.chat_model.clone();
    let provider = build_provider(&config).map_err(|e| ApiError::Upstream(e.to_string()))?;
    Ok((provider, label, chat_model))
}

pub(crate) async fn load_real_web_search(
    store: &Store,
) -> Result<Option<Arc<dyn WebSearchProvider>>, ApiError> {
    use storage::SettingRepository;
    let Some(setting) = store.find_setting_by_key(SETTING_WEB_SEARCH_PROVIDER).await? else {
        return Ok(None);
    };
    let Some(secret) = store.get_web_search_secret(&setting.value).await? else {
        return Ok(None);
    };
    if secret.endpoint == "mock" || secret.endpoint.starts_with("mock://") {
        return Ok(None);
    }
    let http = HttpWebSearchProvider::new(secret.endpoint, secret.api_key)?;
    Ok(Some(Arc::new(http)))
}

async fn load_web_search(store: &Store) -> Result<Option<Arc<dyn WebSearchProvider>>, ApiError> {
    use storage::SettingRepository;
    let setting = store
        .find_setting_by_key(SETTING_WEB_SEARCH_PROVIDER)
        .await?;
    if let Some(setting) = setting {
        if let Some(secret) = store.get_web_search_secret(&setting.value).await? {
            if secret.endpoint == "mock" || secret.endpoint.starts_with("mock://") {
                return Ok(Some(Arc::new(MockWebSearchProvider::new())));
            }
            let http = HttpWebSearchProvider::new(secret.endpoint, secret.api_key)?;
            return Ok(Some(Arc::new(http)));
        }
    }
    // Default mock so online mode works in local/dev without config.
    Ok(Some(Arc::new(MockWebSearchProvider::new())))
}

async fn dedupe_threshold(store: &Store) -> Result<f32, ApiError> {
    use storage::SettingRepository;
    Ok(store
        .find_setting_by_key(SETTING_DEDUPE_THRESHOLD)
        .await?
        .and_then(|s| s.value.parse().ok())
        .unwrap_or(0.98))
}

pub async fn submit_answer(
    state: &AppState,
    session_id: &str,
    question_id: &str,
    answer_text: Option<String>,
    selected_option: Option<String>,
    time_taken_ms: Option<i64>,
    rating: Option<String>,
) -> Result<AnswerResponse, ApiError> {
    let session = state
        .store
        .get_session(session_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if session.ended_at.is_some() {
        return Err(ApiError::Invalid("session already ended"));
    }
    let question = state
        .store
        .get_question(question_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let links = state.store.list_session_questions(session_id).await?;
    if !links.iter().any(|l| l.question_id == question_id) {
        return Err(ApiError::Invalid("question not in session"));
    }

    let kind = QuestionKind::parse(&question.kind).map_err(ApiError::Invalid)?;
    let grade = match kind {
        QuestionKind::Mcq => {
            let selected = selected_option
                .as_deref()
                .ok_or(ApiError::Invalid("selected_option required"))?;
            grade_mcq(&question, selected)?
        }
        QuestionKind::Written => {
            let answer = answer_text
                .as_deref()
                .ok_or(ApiError::Invalid("answer_text required"))?;
            grade_written(state, &question, answer).await
        }
    };

    let feedback = serde_json::to_value(&grade.feedback)
        .map_err(|_| ApiError::Invalid("feedback serialize failed"))?;
    let attempt = state
        .store
        .create_attempt(NewAttemptRow {
            question_id: question_id.to_owned(),
            session_id: Some(session_id.to_owned()),
            test_id: None,
            answer_text,
            selected_option,
            score: grade.score,
            verdict: grade.verdict.as_str().to_owned(),
            feedback,
            graded_by: grade.graded_by.as_str().to_owned(),
            confidence: grade.confidence,
            time_taken_ms,
        })
        .await?;

    crate::outbox::emit(
        state,
        study_core::EVENT_QUESTION_ANSWERED,
        serde_json::json!({
            "question_id": question_id,
            "attempt_id": attempt.id,
            "subject_id": session.subject_id,
        }),
    )
    .await;

    let resolved = state
        .store
        .get_resolved(Some(&session.subject_id))
        .await?;
    let explicit = if let Some(raw) = rating {
        Some(study_core::ReviewRating::parse(&raw).map_err(ApiError::Invalid)?)
    } else {
        None
    };
    record_learning_outcome(state, &attempt, &question, &resolved, false, true, explicit, false, None).await?;

    let low_confidence = grade.confidence.map(|c| c < 0.55).unwrap_or(false);
    Ok(AnswerResponse {
        attempt,
        question,
        low_confidence,
    })
}

pub(crate) async fn grade_written(state: &AppState, question: &Question, answer: &str) -> questions::GradeResult {
    let source_text = match citation_source_text(&state.store, question).await {
        Ok(text) => text,
        Err(err) => {
            tracing::warn!(error = ?err, "written grade skipped source text");
            String::new()
        }
    };
    let loaded = load_chat_provider(state).await;
    let Ok((provider, provider_label, chat_model)) = loaded else {
        tracing::warn!("written grade has no provider");
        return grade_written_overlap(answer, question.model_answer.clone());
    };
    let messages = [
        ChatMessage {
            role: "system".into(),
            content: grading_system_prompt(),
        },
        ChatMessage {
            role: "user".into(),
            content: grading_user_prompt(
                &question.stem,
                question.model_answer.as_deref().unwrap_or(""),
                answer,
                &source_text,
            ),
        },
    ];
    let raw = match provider.chat(&messages).await {
        Ok(raw) => raw,
        Err(err) => {
            tracing::warn!(error = %err, "written grade model failed");
            return grade_written_overlap(answer, question.model_answer.clone());
        }
    };
    let _ = state
        .store
        .create_usage_event(NewUsageEvent {
            provider: provider_label,
            model: chat_model,
            kind: "grading".into(),
            tokens_in: 0,
            tokens_out: 0,
        })
        .await;
    match grade_from_ai_json(&raw, question.model_answer.clone()) {
        Ok(grade) => grade,
        Err(err) => {
            tracing::warn!(error = ?err, "written grade json rejected");
            grade_written_overlap(answer, question.model_answer.clone())
        }
    }
}

pub(crate) async fn citation_source_text(store: &Store, question: &Question) -> Result<String, ApiError> {
    let citation: study_core::Citation = serde_json::from_value(question.citations.clone())
        .map_err(|_| ApiError::Invalid("invalid citations"))?;
    match citation {
        study_core::Citation::Notes { chunk_ids } => {
            let mut parts = Vec::new();
            for id in chunk_ids {
                if let Some(chunk) = store.get_chunk(&id).await? {
                    parts.push(chunk.text);
                }
            }
            Ok(parts.join("\n\n"))
        }
        study_core::Citation::Online { url, excerpt } => Ok(format!("{url}\n{excerpt}")),
    }
}

pub async fn get_question_settings(store: &Store) -> Result<QuestionSettings, ApiError> {
    Ok(store.get_question_settings().await?)
}

pub async fn update_question_settings(
    store: &Store,
    settings: QuestionSettings,
) -> Result<QuestionSettings, ApiError> {
    Ok(store.update_question_settings(settings).await?)
}
