use chrono::{DateTime, Duration, NaiveDate, Utc};
use learning::{local_date, REVIEW_SECONDS_PER_CARD};
use study_core::tz::{resolve, Zone};
use serde_json::{json, Value};
use storage::SettingRepository;
use study_core::{
    subject_setting_key, CardState, LearningSettingsPatch, NewSetting, ResolvedLearningSettings,
    SETTING_FSRS_AUTO_TUNE, SETTING_FSRS_WEIGHTS, SETTING_MAX_INTERVAL, SETTING_SCHEDULE_UPDATED_AT,
};

use crate::error::ApiError;
use crate::flags;
use crate::learning_services::{due_queue, get_resolved_settings, streak_info};
use crate::state::AppState;

pub async fn stored_model(
    state: &AppState,
    subject_id: Option<&str>,
) -> Result<(Option<[f64; 17]>, Option<u32>), ApiError> {
    let weights = read_weights(state).await?;
    let interval = if let Some(subject_id) = subject_id {
        match read_u32(state, &subject_setting_key(subject_id, SETTING_MAX_INTERVAL)).await? {
            Some(value) => Some(value),
            None => read_u32(state, SETTING_MAX_INTERVAL).await?,
        }
    } else {
        read_u32(state, SETTING_MAX_INTERVAL).await?
    };
    Ok((weights, interval))
}

pub async fn project_settings(
    state: &AppState,
    subject_id: Option<&str>,
    resolved: ResolvedLearningSettings,
) -> Result<Value, ApiError> {
    let mut value = serde_json::to_value(&resolved).unwrap_or_else(|_| json!({}));
    if !flags::enabled(state, "fsrs_model").await {
        return Ok(value);
    }
    let (weights, interval) = stored_model(state, subject_id).await?;
    let updated = read_text(state, SETTING_SCHEDULE_UPDATED_AT).await?;
    let auto = read_text(state, SETTING_FSRS_AUTO_TUNE)
        .await?
        .map(|value| value == "true")
        .unwrap_or(false);
    if let Some(settings) = value.get_mut("settings").and_then(|item| item.as_object_mut()) {
        settings.insert(
            "fsrs_weights".into(),
            weights.map(|weights| json!(weights.to_vec())).unwrap_or(Value::Null),
        );
        settings.insert(
            "maximum_interval_days".into(),
            interval.map(|days| json!(days)).unwrap_or(Value::Null),
        );
        settings.insert(
            "schedule_updated_at".into(),
            updated.map(Value::String).unwrap_or(Value::Null),
        );
        settings.insert("fsrs_auto_tune".into(), json!(auto));
    }
    Ok(value)
}

pub async fn apply_fsrs_patch(
    state: &AppState,
    subject_id: Option<&str>,
    body: &Value,
) -> Result<(), ApiError> {
    if !flags::enabled(state, "fsrs_model").await {
        return Ok(());
    }
    let mut changed = false;
    if let Some(subject_id) = subject_id {
        if body.get("maximum_interval_days").is_some() {
            let key = subject_setting_key(subject_id, SETTING_MAX_INTERVAL);
            write_interval(state, &key, body.get("maximum_interval_days")).await?;
            changed = true;
        }
    } else {
        if body.get("fsrs_weights").is_some() {
            write_weights(state, body.get("fsrs_weights")).await?;
            changed = true;
        }
        if body.get("maximum_interval_days").is_some() {
            write_interval(state, SETTING_MAX_INTERVAL, body.get("maximum_interval_days")).await?;
            changed = true;
        }
        if let Some(flag) = body.get("fsrs_auto_tune").and_then(|value| value.as_bool()) {
            write_text(state, SETTING_FSRS_AUTO_TUNE, if flag { "true" } else { "false" }).await?;
        }
    }
    if changed {
        write_text(state, SETTING_SCHEDULE_UPDATED_AT, &state.clock.now_rfc3339()).await?;
    }
    Ok(())
}

pub async fn reset_fsrs(state: &AppState) -> Result<Value, ApiError> {
    if !flags::enabled(state, "fsrs_model").await {
        return Err(ApiError::NotFound);
    }
    delete_key(state, SETTING_FSRS_WEIGHTS).await?;
    delete_key(state, SETTING_MAX_INTERVAL).await?;
    write_text(state, SETTING_SCHEDULE_UPDATED_AT, &state.clock.now_rfc3339()).await?;
    let resolved = get_resolved_settings(state, None).await?;
    project_settings(state, None, resolved).await
}

pub async fn forecast(state: &AppState, days: u32) -> Result<Value, ApiError> {
    if !flags::enabled(state, "review_load").await {
        return Err(ApiError::NotFound);
    }
    let resolved = get_resolved_settings(state, None).await?;
    let resolved_tz = resolve(&resolved.settings.timezone);
    let today = local_date(state.clock.now_utc(), &resolved_tz.label);
    let counts = bucket_counts(state, today, resolved_tz.zone, days).await?;
    let days_json = counts
        .into_iter()
        .map(|(date, count)| json!({ "date": date.format("%Y-%m-%d").to_string(), "count": count }))
        .collect::<Vec<_>>();
    Ok(json!({ "timezone": resolved_tz.label, "days": days_json }))
}

pub async fn projection(state: &AppState, requested: f64) -> Result<Value, ApiError> {
    if !flags::enabled(state, "review_load").await {
        return Err(ApiError::NotFound);
    }
    if !(0.7..=0.99).contains(&requested) {
        return Err(ApiError::Invalid("desired_retention must be 0.7..=0.99"));
    }
    let resolved = get_resolved_settings(state, None).await?;
    let resolved_tz = resolve(&resolved.settings.timezone);
    let today = local_date(state.clock.now_utc(), &resolved_tz.label);
    let counts = bucket_counts(state, today, resolved_tz.zone, 7).await?;
    let mean = counts.iter().map(|(_, count)| *count as f64).sum::<f64>() / 7.0;
    let current = resolved.settings.desired_retention;
    let scaled = if current == 0.0 {
        mean
    } else {
        mean * (current / requested)
    };
    Ok(json!({
        "desired_retention": requested,
        "projected_daily_cards": scaled.round() as i64,
    }))
}

pub async fn next_batch(state: &AppState) -> Result<Value, ApiError> {
    if !flags::enabled(state, "review_load").await {
        return Err(ApiError::NotFound);
    }
    use storage::QuestionRepository;
    use storage::SubjectRepository;
    let items = due_queue(state, None).await?;
    let mut grouped: std::collections::HashMap<String, Vec<(String, bool)>> = std::collections::HashMap::new();
    for item in items {
        let Some(question) = state.store.get_question(&item.question_id).await? else {
            continue;
        };
        grouped
            .entry(question.subject_id)
            .or_default()
            .push((item.question_id, item.overdue_days > 0.0));
    }
    let Some((subject_id, cards)) = grouped.into_iter().max_by(|left, right| {
        let score = |cards: &Vec<(String, bool)>| {
            let overdue = cards.iter().filter(|(_, overdue)| *overdue).count();
            (overdue, cards.len())
        };
        score(&left.1).cmp(&score(&right.1))
    }) else {
        return Ok(empty_batch());
    };
    let title = state
        .store
        .get_subject(&subject_id)
        .await?
        .map(|subject| subject.name)
        .unwrap_or_else(|| "Deleted subject".into());
    let overdue = cards.iter().any(|(_, overdue)| *overdue);
    let ids: Vec<String> = cards.into_iter().take(20).map(|(id, _)| id).collect();
    let minutes = ((ids.len() as u32) * REVIEW_SECONDS_PER_CARD).div_ceil(60);
    let streak = streak_info(state).await?;
    let settings = get_resolved_settings(state, None).await?;
    let multiplier = if streak.current >= 1 {
        let bonus = (streak.current as f64 * settings.settings.points.streak_bonus_per_day)
            .min(settings.settings.points.streak_bonus_cap);
        1.0 + bonus
    } else {
        1.0
    };
    Ok(json!({
        "title": title,
        "reason": if overdue { "overdue" } else { "due" },
        "question_ids": ids,
        "estimated_minutes": minutes,
        "points_multiplier": multiplier,
    }))
}

fn empty_batch() -> Value {
    json!({
        "title": null,
        "reason": null,
        "question_ids": [],
        "estimated_minutes": 0,
        "points_multiplier": 1,
    })
}

pub async fn due_object(state: &AppState, subject_id: Option<&str>) -> Result<Value, ApiError> {
    use storage::QuestionRepository;
    use storage::SubjectRepository;
    let items = due_queue(state, subject_id).await?;
    let cards = storage::CardStateRepository::list_all(&state.store).await?;
    let mean = if cards.is_empty() {
        0.0
    } else {
        cards.iter().map(|card| card.stability).sum::<f64>() / cards.len() as f64
    };
    let mut subjects = std::collections::BTreeSet::new();
    let mut projected = Vec::new();
    for item in &items {
        let Some(question) = state.store.get_question(&item.question_id).await? else {
            continue;
        };
        subjects.insert(question.subject_id.clone());
        if projected.len() >= 500 {
            continue;
        }
        let subject_name = state
            .store
            .get_subject(&question.subject_id)
            .await?
            .map(|subject| subject.name)
            .unwrap_or_else(|| "Deleted subject".into());
        let title: String = question.stem.chars().take(120).collect();
        let mut value = serde_json::to_value(item).unwrap_or_else(|_| json!({}));
        if let Some(object) = value.as_object_mut() {
            object.insert("subject_id".into(), json!(question.subject_id));
            object.insert("subject_name".into(), json!(subject_name));
            object.insert("question_title".into(), json!(title));
        }
        projected.push(value);
    }
    let minutes = ((items.len() as u32) * REVIEW_SECONDS_PER_CARD).div_ceil(60);
    Ok(json!({
        "items": projected,
        "estimated_review_minutes": minutes,
        "mean_stability_days": mean,
        "subjects_due": subjects.len(),
    }))
}

pub fn dashboard_extra(value: &mut Value, minutes: u32, subjects_due: usize) {
    if let Some(object) = value.as_object_mut() {
        object.insert("estimated_review_minutes".into(), json!(minutes));
        object.insert("subjects_due".into(), json!(subjects_due));
    }
}

pub fn spawn_optimize(state: AppState, job_id: String) {
    let user_id = storage::tenant_user_id();
    tokio::spawn(async move {
        storage::with_tenant_user(user_id, async move {
            let outcome = run_optimize(&state).await;
            match outcome {
                Ok(()) => {
                    let _ = state
                        .store
                        .update_job(&job_id, "succeeded", 100, None, true)
                        .await;
                }
                Err(message) => {
                    let _ = state
                        .store
                        .update_job(&job_id, "failed", 0, Some(message), true)
                        .await;
                }
            }
        })
        .await;
    });
}

async fn run_optimize(state: &AppState) -> Result<(), String> {
    let count = state.store.count_review_logs().await.map_err(|e| e.to_string())?;
    if count < 50 {
        return Err("not enough reviews".into());
    }
    let ratings = state.store.review_ratings().await.map_err(|e| e.to_string())?;
    let weights = learning::fit_weights(&ratings).map_err(|err| err.to_string())?;
    if weights.iter().any(|value| !value.is_finite()) {
        return Err("non-finite weight".into());
    }
    let raw = serde_json::to_string(&weights.to_vec()).map_err(|_| "weights".to_string())?;
    write_text(state, SETTING_FSRS_WEIGHTS, &raw)
        .await
        .map_err(|_| "settings write failed".to_string())?;
    write_text(state, SETTING_SCHEDULE_UPDATED_AT, &state.clock.now_rfc3339())
        .await
        .map_err(|_| "settings write failed".to_string())?;
    Ok(())
}

async fn bucket_counts(
    state: &AppState,
    today: NaiveDate,
    zone: Zone,
    days: u32,
) -> Result<Vec<(NaiveDate, u32)>, ApiError> {
    let cards = storage::CardStateRepository::list_all(&state.store).await?;
    let mut counts = vec![0u32; days as usize];
    let start_today = zone.day_start_utc(today);
    let end = today + Duration::days(i64::from(days) - 1);
    for card in cards {
        let Some(due) = parse_due(&card) else {
            continue;
        };
        if due <= start_today {
            counts[0] += 1;
            continue;
        }
        let date = zone.local_date(due);
        if date >= today && date <= end {
            let index = (date - today).num_days() as usize;
            if index < counts.len() {
                counts[index] += 1;
            }
        }
    }
    Ok((0..days)
        .map(|index| (today + Duration::days(i64::from(index)), counts[index as usize]))
        .collect())
}

fn parse_due(card: &CardState) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(&card.due)
        .ok()
        .map(|value| value.with_timezone(&Utc))
}

async fn read_text(state: &AppState, key: &str) -> Result<Option<String>, ApiError> {
    Ok(state
        .store
        .find_setting_by_key(key)
        .await?
        .map(|setting| setting.value))
}

async fn read_u32(state: &AppState, key: &str) -> Result<Option<u32>, ApiError> {
    Ok(read_text(state, key).await?.and_then(|value| value.parse().ok()))
}

async fn read_weights(state: &AppState) -> Result<Option<[f64; 17]>, ApiError> {
    let Some(raw) = read_text(state, SETTING_FSRS_WEIGHTS).await? else {
        return Ok(None);
    };
    let values: Vec<f64> = serde_json::from_str(&raw).unwrap_or_default();
    if values.len() != 17 || values.iter().any(|value| !value.is_finite()) {
        return Ok(None);
    }
    let mut weights = [0.0; 17];
    weights.copy_from_slice(&values);
    Ok(Some(weights))
}

async fn write_text(state: &AppState, key: &str, value: &str) -> Result<(), ApiError> {
    if let Some(existing) = state.store.find_setting_by_key(key).await? {
        state
            .store
            .update_setting(
                &existing.id,
                NewSetting {
                    key: key.to_owned(),
                    value: value.to_owned(),
                },
            )
            .await?;
    } else {
        state
            .store
            .create_setting(NewSetting {
                key: key.to_owned(),
                value: value.to_owned(),
            })
            .await?;
    }
    Ok(())
}

async fn delete_key(state: &AppState, key: &str) -> Result<(), ApiError> {
    if let Some(existing) = state.store.find_setting_by_key(key).await? {
        state.store.delete_setting(&existing.id).await?;
    }
    Ok(())
}

async fn write_interval(state: &AppState, key: &str, value: Option<&Value>) -> Result<(), ApiError> {
    match value {
        None | Some(Value::Null) => delete_key(state, key).await?,
        Some(Value::Number(number)) => {
            let days = number
                .as_u64()
                .filter(|days| (1..=36500).contains(days))
                .ok_or(ApiError::Invalid("maximum_interval_days must be 1..=36500"))?;
            write_text(state, key, &days.to_string()).await?;
        }
        _ => return Err(ApiError::Invalid("maximum_interval_days must be 1..=36500")),
    }
    Ok(())
}

async fn write_weights(state: &AppState, value: Option<&Value>) -> Result<(), ApiError> {
    match value {
        None | Some(Value::Null) => delete_key(state, SETTING_FSRS_WEIGHTS).await?,
        Some(Value::Array(items)) if items.len() == 17 => {
            let mut weights = Vec::new();
            for item in items {
                let number = item
                    .as_f64()
                    .filter(|number| number.is_finite())
                    .ok_or(ApiError::Invalid("fsrs_weights must be 17 finite numbers"))?;
                weights.push(number);
            }
            let raw = serde_json::to_string(&weights)
                .map_err(|_| ApiError::Invalid("fsrs_weights must be 17 finite numbers"))?;
            write_text(state, SETTING_FSRS_WEIGHTS, &raw).await?;
        }
        _ => return Err(ApiError::Invalid("fsrs_weights must be 17 finite numbers")),
    }
    Ok(())
}

pub async fn save_plain_patch(
    state: &AppState,
    subject_id: Option<&str>,
    patch: LearningSettingsPatch,
) -> Result<ResolvedLearningSettings, ApiError> {
    crate::learning_services::patch_learning_settings(state, subject_id, patch).await
}
