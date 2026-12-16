//! Phase 4: inference mode, quiz sessions, test list, transcript, cited answers, streak milestones.

use std::sync::Arc;

use ai::{
    build_provider, mask_api_key, ChatMessage, CloudProvider, Provider, ProviderConfig, ProviderKind,
    TemplateProvider,
};
use chrono::{DateTime, Utc};
use learning::{next_streak_milestone, QUIZ_PASS_SCORE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use storage::{
    AiProviderRepository, AttemptRepository, CardStateRepository, CreditsRepository,
    IntegrityEventRepository, QuestionRepository, SearchRepository, SourceRepository,
    StudySessionRepository, SubjectRepository, TopicRepository,
};
use study_core::{Page, SearchHit, SearchQuery, SessionScope, StudySession};

use crate::auth_context::optional_user;
use crate::error::ApiError;
use crate::flags;
use crate::middleware::auth::AuthUser;
use crate::routes::credits::ensure_cloud_spend;
use crate::state::AppState;
use axum::http::HeaderMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionKinds {
    pub mcq: bool,
    pub written: bool,
}

impl Default for SessionKinds {
    fn default() -> Self {
        Self {
            mcq: true,
            written: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceModeBody {
    pub mode: String,
    pub provider_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InferenceModeView {
    pub mode: String,
    pub provider_id: Option<String>,
    pub has_api_key: Option<bool>,
    pub api_key_hint: Option<String>,
    pub platform_key_configured: bool,
}

fn platform_key_configured() -> bool {
    std::env::var("CLOUD_AI_API_KEY")
        .ok()
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
}

pub async fn get_inference_mode(state: &AppState) -> Result<InferenceModeView, ApiError> {
    if !flags::enabled(state, "inference_mode").await {
        return Err(ApiError::NotFound);
    }
    let row = state.store.get_inference_mode().await?;
    let mode = row
        .as_ref()
        .map(|row| row.mode.clone())
        .unwrap_or_else(|| "template".into());
    let provider_id = row.and_then(|row| row.provider_id);
    decorate_gateway(state, mode, provider_id).await
}

async fn decorate_gateway(
    state: &AppState,
    mode: String,
    provider_id: Option<String>,
) -> Result<InferenceModeView, ApiError> {
    let mut view = InferenceModeView {
        mode: mode.clone(),
        provider_id: provider_id.clone(),
        has_api_key: None,
        api_key_hint: None,
        platform_key_configured: false,
    };
    match mode.as_str() {
        "cloud" => {
            view.platform_key_configured = platform_key_configured();
        }
        "local" | "byok" => {
            if let Some(id) = provider_id.as_deref() {
                if let Some(secret) = state.store.get_provider_secret(id).await? {
                    let has = secret
                        .api_key
                        .as_deref()
                        .map(|key| !key.trim().is_empty())
                        .unwrap_or(false);
                    view.has_api_key = Some(has);
                    view.api_key_hint = secret
                        .api_key
                        .as_deref()
                        .filter(|key| !key.trim().is_empty())
                        .map(mask_api_key);
                } else {
                    view.has_api_key = Some(false);
                }
            } else {
                view.has_api_key = Some(false);
            }
        }
        _ => {}
    }
    Ok(view)
}

pub async fn put_inference_mode(
    state: &AppState,
    headers: &HeaderMap,
    body: InferenceModeBody,
) -> Result<InferenceModeView, ApiError> {
    if !flags::enabled(state, "inference_mode").await {
        return Err(ApiError::NotFound);
    }
    let raw = body.mode.trim();
    // The settings screen labels bring-your-own-key as "byo".
    let mode = if raw == "byo" { "byok" } else { raw };
    match mode {
        "template" | "local" | "byok" | "cloud" => {}
        _ => return Err(ApiError::Invalid("invalid")),
    }
    let user = optional_user(state, headers).await;
    if mode == "cloud" && user.is_none() {
        return Err(ApiError::Unauthorized);
    }
    let provider_id = match mode {
        "template" | "cloud" => None,
        "local" | "byok" => {
            let id = body
                .provider_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or(ApiError::Invalid("provider_id required"))?;
            let secret = state
                .store
                .get_provider_secret(id)
                .await?
                .ok_or(ApiError::Invalid("invalid"))?;
            let expected = if mode == "local" {
                "ollama"
            } else {
                "openai_compatible"
            };
            if secret.kind != expected {
                return Err(ApiError::Invalid("invalid"));
            }
            Some(id.to_owned())
        }
        _ => None,
    };
    let previous = state.store.get_inference_mode().await?;
    let row = state
        .store
        .set_inference_mode(mode, provider_id.as_deref())
        .await?;
    let changed = previous
        .as_ref()
        .map(|old| old.mode != row.mode || old.provider_id != row.provider_id)
        .unwrap_or(true);
    if changed {
        let _ = state.store.mark_all_needs_reembed().await?;
    }
    decorate_gateway(state, row.mode, row.provider_id).await
}

pub async fn test_inference_mode(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Value, ApiError> {
    if !flags::enabled(state, "inference_mode").await {
        return Err(ApiError::NotFound);
    }
    let row = state.store.get_inference_mode().await?;
    let mode = row
        .as_ref()
        .map(|row| row.mode.as_str())
        .unwrap_or("template");
    if mode != "cloud" {
        return Err(ApiError::Invalid("invalid"));
    }
    if optional_user(state, headers).await.is_none() {
        return Err(ApiError::Unauthorized);
    }
    let provider = CloudProvider::from_env().map_err(|err| ApiError::Upstream(err.to_string()))?;
    provider
        .chat(&[ChatMessage {
            role: "user".into(),
            content: "ping".into(),
        }])
        .await
        .map_err(|err| ApiError::Upstream(err.to_string()))?;
    Ok(json!({ "ok": true }))
}

pub async fn resolve_mode_provider(
    state: &AppState,
    cloud_user: Option<&AuthUser>,
) -> Result<(Arc<dyn Provider>, String, String, Option<String>), ApiError> {
    if !flags::enabled(state, "inference_mode").await {
        return crate::services::load_generation_provider(state, cloud_user, 1).await;
    }
    let row = state.store.get_inference_mode().await?;
    let mode = row
        .as_ref()
        .map(|row| row.mode.as_str())
        .unwrap_or("template");
    let provider_id = row.as_ref().and_then(|row| row.provider_id.clone());
    match mode {
        "template" => {
            let provider = TemplateProvider::new(32).map_err(|err| ApiError::Upstream(err.to_string()))?;
            Ok((Arc::new(provider), "template".into(), "template".into(), None))
        }
        "cloud" => {
            let user = cloud_user.ok_or(ApiError::Unauthorized)?;
            let reservation = ensure_cloud_spend(state, &user.user_id, 1).await?;
            match CloudProvider::from_env() {
                Ok(provider) => {
                    let model = std::env::var("CLOUD_AI_CHAT_MODEL")
                        .unwrap_or_else(|_| "gpt-4o-mini".into());
                    Ok((provider, "cloud".into(), model, Some(reservation)))
                }
                Err(err) => {
                    let _ = state.store.release_reservation(&reservation).await;
                    tracing::warn!(error = %err, "cloud provider failed; template fallback");
                    let provider =
                        TemplateProvider::new(32).map_err(|e| ApiError::Upstream(e.to_string()))?;
                    Ok((Arc::new(provider), "template".into(), "template".into(), None))
                }
            }
        }
        "local" | "byok" => {
            let Some(id) = provider_id else {
                let provider =
                    TemplateProvider::new(32).map_err(|err| ApiError::Upstream(err.to_string()))?;
                return Ok((Arc::new(provider), "template".into(), "template".into(), None));
            };
            match state.store.get_provider_secret(&id).await? {
                Some(secret) => {
                    let kind = match secret.kind.as_str() {
                        "ollama" => ProviderKind::Ollama,
                        "openai_compatible" => ProviderKind::OpenAiCompatible,
                        _ => ProviderKind::Mock,
                    };
                    let config = ProviderConfig {
                        id: secret.id.clone(),
                        name: secret.name.clone(),
                        kind,
                        base_url: secret.base_url.clone(),
                        api_key: secret.api_key.clone(),
                        chat_model: secret.chat_model.clone(),
                        embedding_model: secret.embedding_model.clone(),
                        embedding_dimensions: secret.embedding_dimensions.max(1) as usize,
                    };
                    match build_provider(&config) {
                        Ok(provider) => Ok((
                            provider,
                            format!("{}:{}", secret.kind, secret.chat_model),
                            secret.chat_model,
                            None,
                        )),
                        Err(err) => {
                            tracing::warn!(error = %err, "provider failed; template fallback");
                            let provider = TemplateProvider::new(32)
                                .map_err(|e| ApiError::Upstream(e.to_string()))?;
                            Ok((Arc::new(provider), "template".into(), "template".into(), None))
                        }
                    }
                }
                None => {
                    let provider =
                        TemplateProvider::new(32).map_err(|err| ApiError::Upstream(err.to_string()))?;
                    Ok((Arc::new(provider), "template".into(), "template".into(), None))
                }
            }
        }
        _ => {
            let provider =
                TemplateProvider::new(32).map_err(|err| ApiError::Upstream(err.to_string()))?;
            Ok((Arc::new(provider), "template".into(), "template".into(), None))
        }
    }
}

pub fn scope_kinds(scope: &Value) -> SessionKinds {
    serde_json::from_value(scope.get("kinds").cloned().unwrap_or(Value::Null)).unwrap_or_default()
}

pub async fn merge_quiz_scope(
    state: &AppState,
    subject_id: &str,
    scope: &mut SessionScope,
    kinds: Option<SessionKinds>,
    weak_only: Option<bool>,
    application_pct: Option<u8>,
    estimated_minutes: Option<u32>,
) -> Result<Value, ApiError> {
    if !flags::enabled(state, "quiz_sessions").await {
        return Ok(serde_json::to_value(scope).unwrap_or_else(|_| json!({})));
    }
    if let Some(kinds) = &kinds {
        if !kinds.mcq && !kinds.written {
            return Err(ApiError::Invalid("invalid"));
        }
    }
    if let Some(pct) = application_pct {
        if pct > 50 {
            return Err(ApiError::Invalid("invalid"));
        }
    }
    if let Some(minutes) = estimated_minutes {
        if !(1..=180).contains(&minutes) {
            return Err(ApiError::Invalid("invalid"));
        }
    }
    let weak = weak_only.unwrap_or(false);
    if weak && scope.topic_ids.is_empty() {
        let world = crate::phase3::weak_topic_ids(state, subject_id).await?;
        scope.topic_ids = world;
    }
    let mut value = serde_json::to_value(scope).unwrap_or_else(|_| json!({}));
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "kinds".into(),
            serde_json::to_value(kinds.unwrap_or_default()).unwrap_or(json!({"mcq":true,"written":true})),
        );
        object.insert("weak_only".into(), json!(weak));
        if let Some(pct) = application_pct {
            object.insert("application_pct".into(), json!(pct));
        }
        if let Some(minutes) = estimated_minutes {
            object.insert("estimated_minutes".into(), json!(minutes));
        }
    }
    Ok(value)
}

pub async fn decorate_session(state: &AppState, session: &StudySession) -> Result<Value, ApiError> {
    let mut value = serde_json::to_value(session).unwrap_or_else(|_| json!({}));
    if !flags::enabled(state, "quiz_sessions").await {
        return Ok(value);
    }
    let attempts = state.store.list_attempts_for_session(&session.id).await?;
    let kinds = scope_kinds(&session.scope);
    if let Some(object) = value.as_object_mut() {
        object.insert("answered_count".into(), json!(attempts.len()));
        object.insert("quiz_length".into(), json!(session.burst_size));
        object.insert("kinds".into(), serde_json::to_value(kinds).unwrap_or(json!({})));
        if let Some(pct) = session.scope.get("application_pct") {
            object.insert("application_pct".into(), pct.clone());
        }
        if let Some(minutes) = session.scope.get("estimated_minutes") {
            object.insert("estimated_minutes".into(), minutes.clone());
        }
        if let Some(weak) = session.scope.get("weak_only") {
            object.insert("weak_only".into(), weak.clone());
        }
    }
    Ok(value)
}

pub async fn maybe_finish_session(state: &AppState, session_id: &str) -> Result<(), ApiError> {
    if !flags::enabled(state, "quiz_sessions").await {
        return Ok(());
    }
    let Some(session) = state.store.get_session(session_id).await? else {
        return Ok(());
    };
    if session.ended_at.is_some() {
        return Ok(());
    }
    let attempts = state.store.list_attempts_for_session(session_id).await?;
    if attempts.len() as i32 >= session.burst_size {
        let _ = state.store.end_session(session_id).await?;
    }
    Ok(())
}

pub async fn decorate_streak(state: &AppState, value: &mut Value) -> Result<(), ApiError> {
    if !flags::enabled(state, "streak_milestones").await {
        return Ok(());
    }
    let Some(object) = value.as_object_mut() else {
        return Ok(());
    };
    let Some(streak) = object.get_mut("streak").and_then(|row| row.as_object_mut()) else {
        return Ok(());
    };
    let current = streak.get("current").and_then(|value| value.as_u64()).unwrap_or(0) as u32;
    match next_streak_milestone(current) {
        Some((days, label)) => {
            streak.insert("next_days".into(), json!(days));
            streak.insert("next_label".into(), json!(label));
        }
        None => {
            streak.insert("next_days".into(), Value::Null);
            streak.insert("next_label".into(), Value::Null);
        }
    }
    Ok(())
}

pub async fn finished_sessions(
    state: &AppState,
    subject_id: Option<&str>,
    pass: Option<bool>,
    limit: u32,
    offset: u32,
) -> Result<Page<Value>, ApiError> {
    if !flags::enabled(state, "quiz_sessions").await {
        return Err(ApiError::NotFound);
    }
    let sessions = state.store.list_finished_sessions(subject_id).await?;
    let mut rows = Vec::new();
    for session in sessions {
        let attempts = state.store.list_attempts_for_session(&session.id).await?;
        let score = if attempts.is_empty() {
            None
        } else {
            Some(attempts.iter().map(|row| row.score as f64).sum::<f64>() / attempts.len() as f64)
        };
        let passed = score.is_some_and(|value| value >= QUIZ_PASS_SCORE);
        if let Some(want) = pass {
            if want != passed {
                continue;
            }
            if want && score.is_none() {
                continue;
            }
        }
        let concept = concept_for(state, &session).await?;
        let duration_s = duration_seconds(session.started_at.as_str(), session.ended_at.as_deref());
        rows.push(json!({
            "id": session.id,
            "subject_id": session.subject_id,
            "concept": concept,
            "score": score,
            "passed": passed,
            "duration_s": duration_s,
            "ended_at": session.ended_at,
        }));
    }
    let total = rows.len();
    let items: Vec<_> = rows
        .into_iter()
        .skip(offset as usize)
        .take(limit as usize)
        .collect();
    let has_more = (offset as usize).saturating_add(items.len()) < total;
    Ok(Page {
        items,
        limit,
        offset,
        has_more,
    })
}

async fn concept_for(state: &AppState, session: &StudySession) -> Result<String, ApiError> {
    let topic_ids = session
        .scope
        .get("topic_ids")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    if let Some(Value::String(id)) = topic_ids.first() {
        if let Some(topic) = state.store.get_topic(id).await? {
            return Ok(topic.title);
        }
    }
    Ok(state
        .store
        .get_subject(&session.subject_id)
        .await?
        .map(|subject| subject.name)
        .unwrap_or_else(|| session.subject_id.clone()))
}

fn duration_seconds(started: &str, ended: Option<&str>) -> Option<i64> {
    let ended = ended?;
    let start = DateTime::parse_from_rfc3339(started)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))?;
    let end = DateTime::parse_from_rfc3339(ended)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))?;
    Some((end - start).num_seconds().max(0))
}

pub async fn retake(state: &AppState, session_id: &str) -> Result<StudySession, ApiError> {
    if !flags::enabled(state, "quiz_sessions").await {
        return Err(ApiError::NotFound);
    }
    let session = state
        .store
        .get_session(session_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let scope: SessionScope = serde_json::from_value(session.scope.clone()).unwrap_or(SessionScope {
        source_ids: Vec::new(),
        topic_ids: Vec::new(),
        question_ids: Vec::new(),
    });
    let burst = session.burst_size.max(1) as u32;
    let created = state
        .store
        .create_session(
            study_core::NewStudySession {
                subject_id: session.subject_id.clone(),
                scope,
                grounding_mode: session.grounding_mode.clone(),
                burst_size: Some(burst),
                mode: Some(session.mode.clone()),
            },
            burst,
        )
        .await?;
    state
        .store
        .update_session_scope(&created.id, session.scope)
        .await?
        .ok_or(ApiError::NotFound)
}

pub async fn recommendation(state: &AppState, subject_id: &str) -> Result<Value, ApiError> {
    if !flags::enabled(state, "quiz_sessions").await {
        return Err(ApiError::NotFound);
    }
    let subject = state
        .store
        .get_subject(subject_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let category = if flags::enabled(state, "subject_taxonomy").await {
        subject.category.clone()
    } else {
        None
    };
    let due = state.store.list_due(&state.clock.now_rfc3339()).await.unwrap_or_default();
    let questions = state
        .store
        .list_questions(study_core::QuestionFilter {
            subject_id: Some(subject_id.to_owned()),
            source_id: None,
            topic_id: None,
            kind: None,
            cognitive_level: None,
            gold: None,
            gold_status: None,
            grounding: None,
            status: None,
        })
        .await?;
    let question_ids: std::collections::HashSet<_> =
        questions.iter().map(|question| question.id.clone()).collect();
    let due_at = due
        .into_iter()
        .filter(|card| question_ids.contains(&card.question_id))
        .map(|card| card.due)
        .min();
    let finished = finished_sessions(state, Some(subject_id), None, 50, 0).await?;
    let last_score = finished
        .items
        .iter()
        .filter_map(|row| row.get("score").and_then(|value| value.as_f64()))
        .next();
    let weak_topic_ids = crate::phase3::weak_topic_ids(state, subject_id).await?;
    Ok(json!({
        "subject_id": subject_id,
        "category": category,
        "due_at": due_at,
        "last_score": last_score,
        "weak_topic_ids": weak_topic_ids.into_iter().take(5).collect::<Vec<_>>(),
    }))
}

pub async fn decorate_test_list(state: &AppState, rows: &mut [Value]) -> Result<(), ApiError> {
    if !flags::enabled(state, "test_list").await {
        return Ok(());
    }
    let titles = state.store.list_test_title_format().await?;
    let by_id: std::collections::HashMap<_, _> = titles
        .into_iter()
        .map(|(id, title, format)| (id, (title, format)))
        .collect();
    for row in rows {
        let Some(id) = row.get("id").and_then(|value| value.as_str()).map(str::to_owned) else {
            continue;
        };
        let subject_id = row
            .get("subject_id")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_owned();
        let (stored_title, format) = by_id
            .get(&id)
            .cloned()
            .unwrap_or((None, "full_exam".into()));
        let title = if let Some(title) = stored_title.filter(|value| !value.is_empty()) {
            title
        } else {
            let name = state
                .store
                .get_subject(&subject_id)
                .await?
                .map(|subject| subject.name)
                .unwrap_or_else(|| "Test".into());
            format!("{name} {format}")
        };
        let attempts = state.store.list_attempts_for_test(&id).await.unwrap_or_default();
        let events = IntegrityEventRepository::list_for_test(&state.store, &id)
            .await
            .unwrap_or_default();
        let exit_count = events
            .iter()
            .filter(|event| event.kind == "focus_lost")
            .count();
        let time_taken_s = row
            .get("submitted_at")
            .and_then(|value| value.as_str())
            .and_then(|submitted| {
                let started = row.get("started_at").and_then(|value| value.as_str())?;
                duration_seconds(started, Some(submitted))
            });
        if let Some(object) = row.as_object_mut() {
            object.insert("title".into(), json!(title));
            object.insert("format".into(), json!(format));
            object.insert("answered_count".into(), json!(attempts.len()));
            object.insert("time_taken_s".into(), json!(time_taken_s));
            object.insert("exit_count".into(), json!(exit_count));
        }
    }
    Ok(())
}

pub async fn apply_test_create_fields(
    state: &AppState,
    test_id: &str,
    subject_id: &str,
    title: Option<&str>,
    format: Option<&str>,
) -> Result<(), ApiError> {
    if !flags::enabled(state, "test_list").await {
        return Ok(());
    }
    let format = match format.unwrap_or("full_exam") {
        value @ ("full_exam" | "midterm" | "short_quiz") => value,
        _ => return Err(ApiError::Invalid("invalid")),
    };
    let title = match title {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.len() > 120 {
                return Err(ApiError::Invalid("invalid"));
            }
            Some(trimmed.to_owned())
        }
        None => {
            let name = state
                .store
                .get_subject(subject_id)
                .await?
                .map(|subject| subject.name)
                .unwrap_or_else(|| "Test".into());
            Some(format!("{name} {format}"))
        }
    };
    state
        .store
        .set_test_title_format(test_id, title.as_deref(), format)
        .await?;
    Ok(())
}

pub fn attach_rubric(questions: &mut [Value], attempts: &[study_core::Attempt]) {
    let count = questions.len().max(1);
    let base = 100 / count;
    let rem = 100 % count;
    for (index, question) in questions.iter_mut().enumerate() {
        let points_max = base + if index < rem { 1 } else { 0 };
        let question_id = question
            .get("id")
            .or_else(|| question.get("question_id"))
            .and_then(|value| value.as_str())
            .unwrap_or("");
        let attempt = attempts.iter().find(|row| row.question_id == question_id);
        let score = attempt.map(|row| row.score as f64).unwrap_or(0.0);
        let points = (points_max as f64 * score).round() as i64;
        let rubric = rubric_for(question, attempt);
        if let Some(object) = question.as_object_mut() {
            object.insert("points".into(), json!(points));
            object.insert("points_max".into(), json!(points_max));
            object.insert("rubric".into(), json!(rubric));
        }
    }
}

fn rubric_for(question: &Value, attempt: Option<&study_core::Attempt>) -> Vec<Value> {
    let kind = question
        .get("kind")
        .and_then(|value| value.as_str())
        .unwrap_or("mcq");
    if kind == "mcq" {
        let satisfied = attempt.is_some_and(|row| row.verdict == "correct" || row.score >= 1.0);
        return vec![json!({"name":"correct option","satisfied":satisfied,"weight":1.0})];
    }
    let feedback = attempt.map(|row| &row.feedback);
    let missing = feedback
        .and_then(|value| value.get("missing_points"))
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let corrections = feedback
        .and_then(|value| value.get("corrections"))
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    if missing.is_empty() {
        let satisfied = attempt.is_some_and(|row| (row.score - 1.0).abs() < f32::EPSILON);
        return vec![json!({"name":"answer","satisfied":satisfied,"weight":1.0})];
    }
    let mut rows = Vec::new();
    let weight = 1.0 / (missing.len() + if corrections.is_empty() { 1 } else { 0 }).max(1) as f64;
    if corrections.is_empty() {
        rows.push(json!({"name":"covered","satisfied":true,"weight":weight}));
    }
    for item in missing {
        let name = item.as_str().unwrap_or("missing").to_owned();
        rows.push(json!({"name":name,"satisfied":false,"weight":weight}));
    }
    rows
}

pub fn attach_exit_durations(timeline: &mut [Value]) {
    for index in 0..timeline.len() {
        let kind = timeline[index]
            .get("kind")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if kind != "focus_lost" {
            if let Some(object) = timeline[index].as_object_mut() {
                object.entry("duration_s".to_owned()).or_insert(Value::Null);
            }
            continue;
        }
        let at = timeline[index]
            .get("at")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        let next = timeline.get(index + 1);
        let duration = next.and_then(|row| {
            if row.get("kind").and_then(|value| value.as_str()) != Some("focus_regained") {
                return None;
            }
            let regained = row.get("at").and_then(|value| value.as_str())?;
            duration_seconds(at, Some(regained))
        });
        if let Some(object) = timeline[index].as_object_mut() {
            object.insert("duration_s".into(), json!(duration));
        }
    }
}

pub async fn search_answer(
    state: &AppState,
    headers: &HeaderMap,
    body: Value,
) -> Result<Value, ApiError> {
    if !flags::enabled(state, "cited_answers").await {
        return Err(ApiError::NotFound);
    }
    let question = body
        .get("question")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(ApiError::Invalid("question required"))?;
    if question.len() > 500 {
        return Err(ApiError::Invalid("invalid"));
    }
    let mut query_body = body.clone();
    if let Some(object) = query_body.as_object_mut() {
        object.insert("query".into(), json!(question));
        object.remove("question");
    }
    let query: SearchQuery = serde_json::from_value(query_body).map_err(|_| ApiError::Invalid("invalid"))?;
    let query = query.normalized().map_err(ApiError::Invalid)?;
    let hits = state
        .store
        .hybrid_search(query, None, None)
        .await?;
    if hits.is_empty() {
        return Ok(json!({"answer":"","citations":[]}));
    }
    let user = optional_user(state, headers).await;
    let mode = state
        .store
        .get_inference_mode()
        .await?
        .map(|row| row.mode)
        .unwrap_or_else(|| "template".into());
    if mode == "cloud" && user.is_none() {
        return Err(ApiError::Unauthorized);
    }
    if mode == "template" || !flags::enabled(state, "inference_mode").await {
        return Ok(template_answer(&hits));
    }
    let (provider, _, _, reservation) =
        resolve_mode_provider(state, user.as_ref()).await?;
    let prompt = build_answer_prompt(question, &hits);
    let reply = match provider
        .chat(&[ChatMessage {
            role: "user".into(),
            content: prompt,
        }])
        .await
    {
        Ok(text) => text,
        Err(err) => {
            if let Some(id) = reservation {
                let _ = state.store.release_reservation(&id).await;
            }
            return Err(ApiError::Upstream(err.to_string()));
        }
    };
    if let Some(id) = reservation {
        let _ = state
            .store
            .settle_reservation(&id, 1, &format!("search:answer:{}", question.len()))
            .await;
    }
    parse_answer_json(&reply, &hits).map_err(|_| ApiError::Upstream("upstream_error".into()))
}

fn template_answer(hits: &[SearchHit]) -> Value {
    let answer = hits
        .first()
        .map(|hit| hit.text.chars().take(500).collect::<String>())
        .unwrap_or_default();
    let citations = hits
        .iter()
        .take(3)
        .map(|hit| {
            json!({
                "hit_id": hit.chunk_id,
                "source_id": hit.source_id,
                "page_ref": hit.page_ref,
                "quote": hit.text.chars().take(240).collect::<String>(),
            })
        })
        .collect::<Vec<_>>();
    json!({ "answer": answer, "citations": citations })
}

fn build_answer_prompt(question: &str, hits: &[SearchHit]) -> String {
    let mut out = format!("Answer as JSON {{\"answer\":\"...\",\"citation_ids\":[\"...\"]}}.\nquestion={question}\n");
    for hit in hits {
        out.push_str(&format!(
            "chunk_id={} source_id={} page_ref={}\n{}\n",
            hit.chunk_id,
            hit.source_id,
            hit.page_ref.as_deref().unwrap_or(""),
            hit.text
        ));
    }
    out
}

fn parse_answer_json(raw: &str, hits: &[SearchHit]) -> Result<Value, ()> {
    let value: Value = serde_json::from_str(raw).map_err(|_| ())?;
    let answer = value
        .get("answer")
        .and_then(|row| row.as_str())
        .unwrap_or("")
        .to_owned();
    let ids = value
        .get("citation_ids")
        .and_then(|row| row.as_array())
        .cloned()
        .unwrap_or_default();
    let allowed: std::collections::HashMap<_, _> =
        hits.iter().map(|hit| (hit.chunk_id.as_str(), hit)).collect();
    let citations = ids
        .into_iter()
        .filter_map(|id| {
            let id = id.as_str()?;
            let hit = allowed.get(id)?;
            Some(json!({
                "hit_id": hit.chunk_id,
                "source_id": hit.source_id,
                "page_ref": hit.page_ref,
                "quote": hit.text.chars().take(240).collect::<String>(),
            }))
        })
        .collect::<Vec<_>>();
    Ok(json!({ "answer": answer, "citations": citations }))
}
