use std::collections::{HashMap, HashSet};

use axum::http::HeaderMap;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use learning::local_date;
use serde_json::{json, Value};
use storage::{
    CreditsRepository, FinalTestRepository, PointsLedgerRepository, QuestionRepository,
    SettingRepository, SourceRepository, StudySessionRepository, SubjectRepository,
};
use study_core::{
    Page, PointsLedgerEntry, QuestionFilter, StudyMode, SyncState, SyncStatus, SyncStatusDevice,
    SETTING_SEMESTER_START,
};

use crate::auth_context::optional_user;
use crate::error::ApiError;
use crate::flags;
use crate::learning_services::get_resolved_settings;
use crate::page::{page_from_rows, PageQuery};
use crate::phase3;
use crate::state::AppState;

pub fn valid_device_id(device_id: &str) -> bool {
    !device_id.is_empty() && device_id.len() <= 128
}

pub async fn record_sync_cursor(
    state: &AppState,
    user_id: &str,
    device_id: &str,
    cursor: Option<&str>,
    update_cursor: bool,
) -> Result<(), ApiError> {
    if !flags::enabled(state, "sync_status").await {
        return Ok(());
    }
    if !valid_device_id(device_id) {
        return Ok(());
    }
    state
        .store
        .upsert_sync_cursor(user_id, device_id, cursor, update_cursor)
        .await?;
    Ok(())
}

pub async fn build_sync_status(state: &AppState, headers: &HeaderMap) -> Result<SyncStatus, ApiError> {
    let user = optional_user(state, headers).await;
    let flag_on = flags::enabled(state, "sync_status").await;
    let online = user.is_some();
    let mut status = SyncStatus {
        state: if online {
            SyncState::Synced
        } else {
            SyncState::Offline
        },
        last_sync_at: None,
        message: if online {
            None
        } else {
            Some("sign in to sync".into())
        },
        encrypted: None,
        devices: None,
    };
    if !flag_on {
        return Ok(status);
    }
    status.encrypted = Some(false);
    if user.is_none() {
        status.devices = Some(vec![]);
        return Ok(status);
    }
    let user = user.expect("user");
    let rows = state.store.list_sync_cursors(&user.user_id).await?;
    let devices: Vec<SyncStatusDevice> = rows
        .iter()
        .map(|row| SyncStatusDevice {
            device_id: row.device_id.clone(),
            last_sync_at: row.last_sync_at.clone(),
        })
        .collect();
    status.devices = Some(devices);
    status.last_sync_at = rows
        .iter()
        .map(|row| row.last_sync_at.as_str())
        .max()
        .map(str::to_owned);
    Ok(status)
}

const LEDGER_REASON_ANSWER: &str = "answer";
const LEDGER_REASON_OVERRIDE: &str = "override_compensation";
const REVIEW_MINUTES: f64 = 0.5;
const PARTIAL_ATTEMPT_MINUTES: f64 = 0.5;
const INGEST_MINUTES_EACH: f64 = 1.0;

pub async fn decorate_balance(
    state: &AppState,
    user_id: &str,
    balance: study_core::CreditsBalance,
) -> Result<Value, ApiError> {
    let mut value = serde_json::to_value(balance).unwrap_or(Value::Null);
    if !flags::enabled(state, "credits_plan").await {
        return Ok(value);
    }
    let plan = state.store.get_credit_plan(user_id).await?;
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "tier".into(),
            json!(plan
                .as_ref()
                .map(|row| row.tier.as_str())
                .unwrap_or("prepaid")),
        );
        object.insert(
            "reset_at".into(),
            json!(plan.as_ref().and_then(|row| row.reset_at.clone())),
        );
        object.insert(
            "auto_reload".into(),
            json!({
                "enabled": plan.as_ref().map(|row| row.auto_reload_enabled).unwrap_or(false),
                "threshold": plan.as_ref().and_then(|row| row.auto_reload_threshold),
                "amount": plan.as_ref().and_then(|row| row.auto_reload_amount),
            }),
        );
    }
    Ok(value)
}

pub async fn decorate_ledger_entry(
    state: &AppState,
    entry: &study_core::CreditsLedgerEntry,
) -> Result<Value, ApiError> {
    let mut value = serde_json::to_value(entry).unwrap_or(Value::Null);
    if !flags::enabled(state, "credits_plan").await {
        return Ok(value);
    }
    let (title, detail) = state.store.ledger_line_labels(entry).await?;
    if let Some(object) = value.as_object_mut() {
        object.insert("title".into(), json!(title));
        object.insert("detail".into(), json!(detail));
    }
    Ok(value)
}

pub async fn ledger_csv_body(state: &AppState, user_id: &str) -> Result<String, ApiError> {
    let rows = state.store.list_ledger(user_id, 5000).await?;
    let mut out = String::from("created_at,kind,amount,title,detail,reference\n");
    for row in rows {
        let (title, detail) = state.store.ledger_line_labels(&row).await?;
        let detail = detail.unwrap_or_default();
        out.push_str(&format!(
            "{},{},{},{},{},{}\n",
            csv_cell(&row.created_at),
            csv_cell(&row.kind),
            row.amount,
            csv_cell(&title),
            csv_cell(&detail),
            csv_cell(row.reference.as_deref().unwrap_or("")),
        ));
    }
    Ok(out)
}

fn csv_cell(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[derive(Debug, Clone)]
struct DateRange {
    from: NaiveDate,
    to: NaiveDate,
    from_s: String,
    to_s: String,
}

pub async fn read_semester_start(state: &AppState) -> Result<Option<String>, ApiError> {
    let row = state.store.find_setting_by_key(SETTING_SEMESTER_START).await?;
    Ok(row
        .map(|s| s.value.trim().to_owned())
        .filter(|value| !value.is_empty()))
}

async fn timezone(state: &AppState) -> Result<String, ApiError> {
    let resolved = get_resolved_settings(state, None).await?;
    Ok(resolved.settings.timezone)
}

fn parse_day(raw: &str) -> Result<NaiveDate, ApiError> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| ApiError::Invalid("invalid date"))
}

fn default_last_30(now: DateTime<Utc>, timezone: &str) -> DateRange {
    let today = local_date(now, timezone);
    let from = today - Duration::days(29);
    DateRange {
        from_s: from.format("%Y-%m-%d").to_string(),
        to_s: today.format("%Y-%m-%d").to_string(),
        from,
        to: today,
    }
}

fn parse_range(
    from: Option<&str>,
    to: Option<&str>,
    now: DateTime<Utc>,
    timezone: &str,
) -> Result<DateRange, ApiError> {
    match (from, to) {
        (None, None) => Ok(default_last_30(now, timezone)),
        (Some(f), Some(t)) => {
            let from = parse_day(f)?;
            let to = parse_day(t)?;
            if from > to {
                return Err(ApiError::Invalid("invalid date range"));
            }
            Ok(DateRange {
                from,
                to,
                from_s: f.to_owned(),
                to_s: t.to_owned(),
            })
        }
        _ => Err(ApiError::Invalid("from and to must both be set")),
    }
}

async fn resolve_export_range(
    state: &AppState,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<DateRange, ApiError> {
    if from.is_some() || to.is_some() {
        let timezone = timezone(state).await?;
        return parse_range(from, to, state.clock.now_utc(), &timezone);
    }
    if flags::enabled(state, "reporting_window").await {
        if let Some(start) = read_semester_start(state).await? {
            let timezone = timezone(state).await?;
            let today = local_date(state.clock.now_utc(), &timezone);
            let from = parse_day(&start)?;
            return Ok(DateRange {
                from,
                to: today,
                from_s: start,
                to_s: today.format("%Y-%m-%d").to_string(),
            });
        }
    }
    let timezone = timezone(state).await?;
    Ok(default_last_30(state.clock.now_utc(), &timezone))
}

fn ledger_local_day(raw: &str, timezone: &str) -> Option<String> {
    let parsed = DateTime::parse_from_rfc3339(raw).ok()?.with_timezone(&Utc);
    Some(local_date(parsed, timezone).format("%Y-%m-%d").to_string())
}

fn event_duration_seconds(started: &str, ended: Option<&str>) -> Option<i64> {
    let ended = ended?;
    let start = DateTime::parse_from_rfc3339(started)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))?;
    let end = DateTime::parse_from_rfc3339(ended)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))?;
    Some((end - start).num_seconds().max(0))
}

fn day_in_range(day: &str, range: &DateRange) -> bool {
    let Ok(day) = NaiveDate::parse_from_str(day, "%Y-%m-%d") else {
        return false;
    };
    day >= range.from && day <= range.to
}

fn local_hour(at: &str, timezone: &str) -> Option<usize> {
    let parsed = DateTime::parse_from_rfc3339(at).ok()?.with_timezone(&Utc);
    Some(study_core::tz::resolve(timezone).zone.local_hour(parsed) as usize)
}

pub async fn apply_semester_patch(
    state: &AppState,
    subject_id: Option<&str>,
    body: &Value,
) -> Result<(), ApiError> {
    if subject_id.is_some() || !flags::enabled(state, "reporting_window").await {
        return Ok(());
    }
    let Some(value) = body.get("semester_start") else {
        return Ok(());
    };
    match value {
        Value::Null => {
            if let Some(existing) = state.store.find_setting_by_key(SETTING_SEMESTER_START).await? {
                state.store.delete_setting(&existing.id).await?;
            }
        }
        Value::String(raw) => {
            if NaiveDate::parse_from_str(raw, "%Y-%m-%d").is_err() {
                return Err(ApiError::Invalid("invalid semester_start"));
            }
            let patch = study_core::NewSetting {
                key: SETTING_SEMESTER_START.to_owned(),
                value: raw.clone(),
            };
            if let Some(existing) = state.store.find_setting_by_key(SETTING_SEMESTER_START).await? {
                state
                    .store
                    .update_setting(
                        &existing.id,
                        study_core::NewSetting {
                            key: SETTING_SEMESTER_START.to_owned(),
                            value: raw.clone(),
                        },
                    )
                    .await?;
            } else {
                state.store.create_setting(patch).await?;
            }
        }
        _ => return Err(ApiError::Invalid("invalid semester_start")),
    }
    Ok(())
}

pub async fn decorate_learning_settings(state: &AppState, value: &mut Value) -> Result<(), ApiError> {
    let settings = value
        .get_mut("settings")
        .and_then(|item| item.as_object_mut());
    let Some(settings) = settings else {
        return Ok(());
    };
    if !flags::enabled(state, "reporting_window").await {
        settings.remove("semester_start");
        return Ok(());
    }
    let stored = read_semester_start(state).await?;
    settings.insert(
        "semester_start".into(),
        stored.map(Value::String).unwrap_or(Value::Null),
    );
    Ok(())
}

pub async fn analytics_window(state: &AppState) -> Result<Value, ApiError> {
    if !flags::enabled(state, "reporting_window").await {
        return Err(ApiError::NotFound);
    }
    let semester_start = read_semester_start(state).await?;
    let timezone = timezone(state).await?;
    let today = local_date(state.clock.now_utc(), &timezone)
        .format("%Y-%m-%d")
        .to_string();
    let (from, to) = match semester_start.as_deref() {
        Some(start) => (Some(start.to_owned()), Some(today)),
        None => (None, None),
    };
    Ok(json!({
        "semester_start": semester_start,
        "from": from,
        "to": to,
    }))
}

fn split_row(
    entry: &PointsLedgerEntry,
    sessions: &HashMap<String, (Option<String>, Option<String>)>,
) -> (i32, i32, i32, i32, bool) {
    if entry.test_id.is_some() {
        return (0, 0, 0, 0, true);
    }
    if entry.reason == LEDGER_REASON_OVERRIDE {
        return (entry.amount, 0, 0, 0, false);
    }
    if entry.reason != LEDGER_REASON_ANSWER {
        return (entry.amount, 0, 0, 0, false);
    }
    let amount = entry.amount;
    let breakdown = &entry.multiplier_breakdown;
    let gold_key = breakdown.get("gold_multiplier").and_then(|v| v.as_f64());
    let streak_key = breakdown.get("streak_bonus").and_then(|v| v.as_f64());
    let gold = gold_key
        .filter(|m| *m > 1.0)
        .map(|m| ((amount as f64) * (m - 1.0) / m).round() as i32)
        .unwrap_or(0);
    let streak = streak_key
        .filter(|b| *b > 0.0)
        .map(|b| ((amount as f64) * b / (1.0 + b)).round() as i32)
        .unwrap_or(0);
    let base = amount - gold - streak;
    let mut reviews = 0;
    let mut quizzes = 0;
    if let Some(attempt_id) = entry.attempt_id.as_deref() {
        if let Some((mode, ended_at)) = sessions.get(attempt_id) {
            let review_due = mode
                .as_deref()
                .and_then(|raw| StudyMode::parse(raw).ok())
                .map(|m| m == StudyMode::ReviewDue)
                .unwrap_or(false);
            if ended_at.is_some() && !review_due {
                quizzes = base;
            } else {
                reviews = base;
            }
        } else {
            reviews = base;
        }
    } else {
        reviews = base;
    }
    (reviews, quizzes, gold, streak, false)
}

pub async fn points_breakdown(
    state: &AppState,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Value, ApiError> {
    if !flags::enabled(state, "points_breakdown").await {
        return Err(ApiError::NotFound);
    }
    let timezone = timezone(state).await?;
    let range = parse_range(from, to, state.clock.now_utc(), &timezone)?;
    let sessions = state.store.attempt_session_lookup().await?;
    let entries = PointsLedgerRepository::list_all(&state.store).await?;
    let mut reviews = 0i32;
    let mut quizzes = 0i32;
    let mut gold = 0i32;
    let mut streak = 0i32;
    let mut total = 0i32;
    for entry in &entries {
        let day = ledger_local_day(&entry.created_at, &timezone);
        let Some(day) = day else { continue };
        if !day_in_range(&day, &range) {
            continue;
        }
        let (r, q, g, s, skip_total) = split_row(entry, &sessions);
        if !skip_total {
            total += entry.amount;
        }
        reviews += r;
        quizzes += q;
        gold += g;
        streak += s;
    }
    let sum = reviews + quizzes + gold + streak;
    reviews += total - sum;
    Ok(json!({
        "from": range.from_s,
        "to": range.to_s,
        "total": total,
        "reviews": reviews,
        "quizzes": quizzes,
        "gold": gold,
        "streak": streak,
    }))
}

fn peak_hour(by_hour: &[f64]) -> Option<Value> {
    if by_hour.iter().all(|v| *v == 0.0) {
        return None;
    }
    let mut best_start = 0usize;
    let mut best_sum = -1.0f64;
    for start in 0..23 {
        let sum = by_hour[start] + by_hour[start + 1];
        if sum > best_sum || (sum == best_sum && start < best_start) {
            best_sum = sum;
            best_start = start;
        }
    }
    Some(json!({
        "start_hour": best_start,
        "end_hour": best_start + 2,
        "minutes": by_hour[best_start].round() as i64 + by_hour[best_start + 1].round() as i64,
    }))
}

pub async fn study_time(
    state: &AppState,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<Value, ApiError> {
    if !flags::enabled(state, "study_time").await {
        return Err(ApiError::NotFound);
    }
    let timezone = timezone(state).await?;
    let range = parse_range(from, to, state.clock.now_utc(), &timezone)?;
    let subjects = state.store.list_subjects().await?;
    let subject_names: HashMap<String, String> = subjects
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let mut by_subject: HashMap<String, f64> = HashMap::new();
    let mut by_modality = HashMap::from([
        ("review".to_owned(), 0.0),
        ("quiz".to_owned(), 0.0),
        ("test".to_owned(), 0.0),
        ("ingest".to_owned(), 0.0),
    ]);
    let mut by_hour = vec![0.0; 24];
    let mut total_unrounded = 0.0;

    for (created_at, subject_id) in state.store.review_logs_with_subject().await? {
        let day = ledger_local_day(&created_at, &timezone);
        if day.as_deref().is_none_or(|d| !day_in_range(d, &range)) {
            continue;
        }
        *by_modality.get_mut("review").unwrap() += REVIEW_MINUTES;
        total_unrounded += REVIEW_MINUTES;
        if let Some(hour) = local_hour(&created_at, &timezone) {
            by_hour[hour] += REVIEW_MINUTES;
        }
        if !subject_id.is_empty() {
            *by_subject.entry(subject_id).or_insert(0.0) += REVIEW_MINUTES;
        }
    }

    let attempt_counts = state.store.session_attempt_counts().await?;
    let sessions = StudySessionRepository::list_finished_sessions(&state.store, None).await?;
    for session in sessions {
        let day = session
            .ended_at
            .as_deref()
            .and_then(|at| ledger_local_day(at, &timezone))
            .or_else(|| ledger_local_day(&session.started_at, &timezone));
        let Some(day) = day else { continue };
        if !day_in_range(&day, &range) {
            continue;
        }
        let review_due = StudyMode::parse(&session.mode)
            .map(|m| m == StudyMode::ReviewDue)
            .unwrap_or(false);
        if review_due {
            continue;
        }
        let minutes = if let Some(ended) = session.ended_at.as_deref() {
            event_duration_seconds(&session.started_at, Some(ended))
                .map(|s| s as f64 / 60.0)
                .unwrap_or(0.0)
        } else {
            let count = attempt_counts.get(&session.id).copied().unwrap_or(0);
            count as f64 * PARTIAL_ATTEMPT_MINUTES
        };
        if minutes <= 0.0 {
            continue;
        }
        *by_modality.get_mut("quiz").unwrap() += minutes;
        total_unrounded += minutes;
        let at = session.ended_at.as_deref().unwrap_or(&session.started_at);
        if let Some(hour) = local_hour(at, &timezone) {
            by_hour[hour] += minutes;
        }
        *by_subject.entry(session.subject_id.clone()).or_insert(0.0) += minutes;
    }

    let tests = FinalTestRepository::list(&state.store, None).await?;
    for test in tests {
        let Some(submitted) = test.submitted_at.as_deref() else {
            continue;
        };
        let day = ledger_local_day(submitted, &timezone);
        if day.as_deref().is_none_or(|d| !day_in_range(d, &range)) {
            continue;
        }
        let minutes = event_duration_seconds(test.started_at.as_deref().unwrap_or(submitted), Some(submitted))
            .map(|s| s as f64 / 60.0)
            .unwrap_or(0.0);
        *by_modality.get_mut("test").unwrap() += minutes;
        total_unrounded += minutes;
        if let Some(hour) = local_hour(submitted, &timezone) {
            by_hour[hour] += minutes;
        }
        *by_subject.entry(test.subject_id.clone()).or_insert(0.0) += minutes;
    }

    let sources = state.store.list_sources(None).await?;
    for source in sources {
        let day = ledger_local_day(&source.created_at, &timezone);
        if day.as_deref().is_none_or(|d| !day_in_range(d, &range)) {
            continue;
        }
        *by_modality.get_mut("ingest").unwrap() += INGEST_MINUTES_EACH;
        total_unrounded += INGEST_MINUTES_EACH;
        if let Some(hour) = local_hour(&source.created_at, &timezone) {
            by_hour[hour] += INGEST_MINUTES_EACH;
        }
        *by_subject.entry(source.subject_id.clone()).or_insert(0.0) += INGEST_MINUTES_EACH;
    }

    let by_subject: Vec<Value> = by_subject
        .into_iter()
        .map(|(subject_id, minutes)| {
            json!({
                "subject_id": subject_id,
                "name": subject_names.get(&subject_id).cloned().unwrap_or(subject_id),
                "minutes": minutes.round() as i64,
            })
        })
        .collect();
  let by_modality_json = json!({
        "review": by_modality["review"].round() as i64,
        "quiz": by_modality["quiz"].round() as i64,
        "test": by_modality["test"].round() as i64,
        "ingest": by_modality["ingest"].round() as i64,
    });
    Ok(json!({
        "total_minutes": total_unrounded.round() as i64,
        "by_subject": by_subject,
        "by_modality": by_modality_json,
        "by_hour": by_hour.iter().map(|v| v.round() as i64).collect::<Vec<_>>(),
        "peak": peak_hour(&by_hour),
        "from": range.from_s,
        "to": range.to_s,
    }))
}

#[derive(Debug, Clone)]
struct ActivityRow {
    kind: String,
    title: String,
    detail: String,
    occurred_at: String,
    dedupe: String,
}

fn trim_stem(stem: &str) -> String {
    let trimmed = stem.trim();
    if trimmed.chars().count() <= 80 {
        trimmed.to_owned()
    } else {
        trimmed.chars().take(80).collect()
    }
}

pub async fn activity_feed(
    state: &AppState,
    limit: u32,
    offset: u32,
) -> Result<Page<Value>, ApiError> {
    if !flags::enabled(state, "activity_feed").await {
        return Err(ApiError::NotFound);
    }
    let query = PageQuery { limit, offset };
    let fetch = query.fetch_limit();
    let timezone = timezone(state).await?;
    let subjects = state.store.list_subjects().await?;
    let subject_names: HashMap<String, String> = subjects
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let mut rows = Vec::new();
    let mut seen_upload = HashSet::new();
    let mut seen_gold = HashSet::new();
    let mut seen_test = HashSet::new();

    let sources = state.store.list_sources(None).await?;
    let mut uploads: Vec<ActivityRow> = sources
        .iter()
        .filter(|s| s.status == "ready")
        .map(|s| ActivityRow {
            kind: "upload".into(),
            title: if s.file_name.is_empty() {
                s.title.clone()
            } else {
                s.file_name.clone()
            },
            detail: subject_names
                .get(&s.subject_id)
                .cloned()
                .unwrap_or_else(|| s.subject_id.clone()),
            occurred_at: s.updated_at.clone(),
            dedupe: format!("upload:{}", s.id),
        })
        .collect();
    uploads.sort_by(|a, b| b.occurred_at.cmp(&a.occurred_at));
    uploads.truncate(fetch as usize);
    for row in uploads {
        seen_upload.insert(row.dedupe.clone());
        rows.push(row);
    }

    let sessions = StudySessionRepository::list_finished_sessions(&state.store, None).await?;
    let mut quizzes: Vec<ActivityRow> = sessions
        .into_iter()
        .filter_map(|session| {
            let ended = session.ended_at.as_deref()?;
            if StudyMode::parse(&session.mode).ok()? == StudyMode::ReviewDue {
                return None;
            }
            Some(ActivityRow {
                kind: "quiz".into(),
                title: subject_names
                    .get(&session.subject_id)
                    .cloned()
                    .unwrap_or_else(|| session.subject_id.clone()),
                detail: "Quiz".into(),
                occurred_at: ended.to_owned(),
                dedupe: format!("quiz:{}", session.id),
            })
        })
        .collect();
    quizzes.sort_by(|a, b| b.occurred_at.cmp(&a.occurred_at));
    quizzes.truncate(fetch as usize);
    rows.extend(quizzes);

    let gold_rows = state.store.gold_facts().await?;
    let questions = state
        .store
        .list_questions(QuestionFilter {
            subject_id: None,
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
    let question_map: HashMap<String, &study_core::Question> =
        questions.iter().map(|q| (q.id.clone(), q)).collect();
    let mut gold_items = Vec::new();
    for fact in gold_rows {
        if !fact.is_gold {
            continue;
        }
        let Some(at) = fact.gold_at.as_deref() else {
            continue;
        };
        let Some(question) = question_map.get(&fact.id) else {
            continue;
        };
        gold_items.push(ActivityRow {
            kind: "gold".into(),
            title: trim_stem(&question.stem),
            detail: "Gold".into(),
            occurred_at: at.to_owned(),
            dedupe: format!("gold:{}", fact.id),
        });
    }
    gold_items.sort_by(|a, b| b.occurred_at.cmp(&a.occurred_at));
    gold_items.truncate(fetch as usize);
    for row in gold_items {
        seen_gold.insert(row.dedupe.clone());
        rows.push(row);
    }

    let mut per_day: HashMap<String, (u32, String)> = HashMap::new();
    for (created_at, _) in state.store.review_logs_with_subject().await? {
        let day = ledger_local_day(&created_at, &timezone).unwrap_or_default();
        per_day
            .entry(day)
            .and_modify(|(count, latest)| {
                *count += 1;
                if created_at > *latest {
                    *latest = created_at.clone();
                }
            })
            .or_insert((1, created_at));
    }
    let mut reviews: Vec<ActivityRow> = per_day
        .into_iter()
        .map(|(_, (count, occurred_at))| {
            let dedupe = format!("review:{occurred_at}");
            ActivityRow {
                kind: "review".into(),
                title: "Review".into(),
                detail: count.to_string(),
                occurred_at,
                dedupe,
            }
        })
        .collect();
    reviews.sort_by(|a, b| b.occurred_at.cmp(&a.occurred_at));
    reviews.truncate(fetch as usize);
    rows.extend(reviews);

    let tests = FinalTestRepository::list(&state.store, None).await?;
    let submitted_test_ids: HashSet<String> = tests
        .iter()
        .filter(|test| test.submitted_at.is_some())
        .map(|test| test.id.clone())
        .collect();
    let mut test_items = Vec::new();
    for test in tests {
        let Some(submitted) = test.submitted_at.as_deref() else {
            continue;
        };
        let title = subject_names
            .get(&test.subject_id)
            .cloned()
            .unwrap_or_else(|| test.subject_id.clone());
        test_items.push(ActivityRow {
            kind: "test".into(),
            title,
            detail: "Test".into(),
            occurred_at: submitted.to_owned(),
            dedupe: format!("test:{}", test.id),
        });
    }
    test_items.sort_by(|a, b| b.occurred_at.cmp(&a.occurred_at));
    test_items.truncate(fetch as usize);
    for row in test_items {
        seen_test.insert(row.dedupe.clone());
        rows.push(row);
    }

    if flags::enabled(state, "outbox").await {
        let outbox = state.store.list_outbox().await?;
        for row in outbox {
            if row.delivered_at.is_none() {
                continue;
            }
            let payload: Value = serde_json::from_str(&row.payload).unwrap_or(Value::Null);
            match row.event_type.as_str() {
                study_core::EVENT_SOURCE_INGESTED => {
                    let id = payload.get("source_id").and_then(|v| v.as_str()).unwrap_or("");
                    let key = format!("upload:{id}");
                    if id.is_empty() || seen_upload.contains(&key) {
                        continue;
                    }
                    if sources.iter().any(|s| s.id == id) {
                        continue;
                    }
                    rows.push(ActivityRow {
                        kind: "upload".into(),
                        title: id.into(),
                        detail: String::new(),
                        occurred_at: row.delivered_at.clone().unwrap_or_default(),
                        dedupe: key,
                    });
                }
                study_core::EVENT_QUESTION_GOLD_CHANGED => {
                    let id = payload
                        .get("question_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let key = format!("gold:{id}");
                    if id.is_empty() || seen_gold.contains(&key) {
                        continue;
                    }
                    if question_map.contains_key(id) {
                        continue;
                    }
                }
                study_core::EVENT_TEST_SUBMITTED => {
                    let id = payload.get("test_id").and_then(|v| v.as_str()).unwrap_or("");
                    let key = format!("test:{id}");
                    if id.is_empty() || seen_test.contains(&key) {
                        continue;
                    }
                    if submitted_test_ids.contains(id) {
                        continue;
                    }
                }
                _ => {}
            }
        }
    }

    rows.sort_by(|left, right| {
        right
            .occurred_at
            .cmp(&left.occurred_at)
            .then_with(|| left.kind.cmp(&right.kind))
    });
    let json_rows: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "kind": row.kind,
                "title": row.title,
                "detail": row.detail,
                "occurred_at": row.occurred_at,
            })
        })
        .collect();
    Ok(page_from_rows(query, json_rows))
}

pub async fn topics_flat(state: &AppState) -> Result<Vec<Value>, ApiError> {
    if !flags::enabled(state, "curriculum").await {
        return Ok(Vec::new());
    }
    let subjects = state.store.list_subjects().await?;
    let mut out = Vec::new();
    for subject in subjects {
        let body = phase3::syllabus(state, &subject.id, false).await?;
        let Some(modules) = body.get("modules").and_then(|v| v.as_array()) else {
            continue;
        };
        for module in modules {
            out.push(json!({
                "id": module.get("id"),
                "title": module.get("title"),
                "mastery_pct": module.get("mastery_pct"),
                "lapse_count": module.get("lapse_count"),
            }));
        }
    }
    Ok(out)
}

pub async fn analytics_export(
    state: &AppState,
    headers: &HeaderMap,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<(String, Value), ApiError> {
    if !flags::enabled(state, "analytics_export").await {
        return Err(ApiError::NotFound);
    }
    let range = resolve_export_range(state, from, to).await?;
    crate::audit::record(
        state,
        headers,
        None,
        "export",
        Some("analytics".to_owned()),
    )
    .await;

    let retention = if flags::enabled(state, "retention_series").await {
        phase3::retention(state).await.unwrap_or_else(|_| json!({}))
    } else {
        json!({
            "retention": null,
            "retention_delta": null,
            "desired_retention": null,
        })
    };

    let study_time = if flags::enabled(state, "study_time").await {
        study_time(state, Some(&range.from_s), Some(&range.to_s)).await?
    } else {
        json!({
            "total_minutes": 0,
            "by_modality": {"review": 0, "quiz": 0, "test": 0, "ingest": 0},
        })
    };

    let points = if flags::enabled(state, "points_breakdown").await {
        points_breakdown(state, Some(&range.from_s), Some(&range.to_s)).await?
    } else {
        json!({
            "total": 0,
            "reviews": 0,
            "quizzes": 0,
            "gold": 0,
            "streak": 0,
        })
    };

    let topics = topics_flat(state).await?;

    let subject_names: HashMap<String, String> = state
        .store
        .list_subjects()
        .await?
        .into_iter()
        .map(|s| (s.id, s.name))
        .collect();
    let timezone = timezone(state).await?;
    let tests = FinalTestRepository::list(&state.store, None).await?;
    let tests_json: Vec<Value> = tests
        .into_iter()
        .filter_map(|test| {
            let submitted = test.submitted_at.as_deref()?;
            let day = ledger_local_day(submitted, &timezone)?;
            if !day_in_range(&day, &range) {
                return None;
            }
            let title = subject_names
                .get(&test.subject_id)
                .cloned()
                .unwrap_or_else(|| test.subject_id.clone());
            Some(json!({
                "id": test.id,
                "title": title,
                "score": test.score,
                "submitted_at": submitted,
            }))
        })
        .collect();

    let body = json!({
        "exported_at": state.clock.now_rfc3339(),
        "from": range.from_s,
        "to": range.to_s,
        "retention": retention,
        "study_time": study_time,
        "points": points,
        "topics": topics,
        "tests": tests_json,
    });
    Ok(("analytics.json".into(), body))
}

const HARD_CARD: f64 = 7.0;
const SLOW_MS: i64 = 25_000;
const CORRECT: f64 = 0.99;

pub async fn quiz_insights(state: &AppState) -> Result<Value, ApiError> {
    let facts = state.store.quiz_attempt_facts().await?;
    let mut by_subject: HashMap<String, SubjectBucket> = HashMap::new();
    let mut seen_miss: HashSet<String> = HashSet::new();
    let mut comeback_ids: HashSet<String> = HashSet::new();
    let mut hard_and_correct = 0u32;
    let mut slow_and_correct = 0u32;
    let mut unsure_and_correct = 0u32;
    let mut marked_hard_and_correct = 0u32;
    let mut quiz_sum = 0.0f64;
    let mut quiz_n = 0u32;
    let mut test_sum = 0.0f64;
    let mut test_n = 0u32;

    for fact in &facts {
        let correct = fact.score >= CORRECT;
        if fact.in_test {
            test_sum += fact.score;
            test_n += 1;
        } else {
            quiz_sum += fact.score;
            quiz_n += 1;
        }
        if seen_miss.contains(&fact.question_id) && correct {
            comeback_ids.insert(fact.question_id.clone());
        }
        if !correct {
            seen_miss.insert(fact.question_id.clone());
        }
        let hard_card = fact.difficulty.is_some_and(|value| value >= HARD_CARD) && correct;
        let slow = fact.time_taken_ms.is_some_and(|value| value >= SLOW_MS) && correct;
        let unsure = fact.confidence.is_some_and(|value| value < 0.55) && correct;
        let marked = fact
            .rating
            .as_deref()
            .is_some_and(|rating| rating == "hard" || rating == "again")
            && correct;
        if hard_card {
            hard_and_correct += 1;
        }
        if slow {
            slow_and_correct += 1;
        }
        if unsure {
            unsure_and_correct += 1;
        }
        if marked {
            marked_hard_and_correct += 1;
        }
        let bucket = by_subject.entry(fact.subject_id.clone()).or_insert_with(|| SubjectBucket {
            name: fact.subject_name.clone(),
            scores: Vec::new(),
            hard_and_correct: 0,
        });
        if bucket.name == "Subject" && fact.subject_name != "Subject" {
            bucket.name = fact.subject_name.clone();
        }
        bucket.scores.push(fact.score);
        if hard_card {
            bucket.hard_and_correct += 1;
        }
    }

    let answered = facts.len() as u32;
    let accuracy = if answered == 0 {
        None
    } else {
        Some(facts.iter().map(|fact| fact.score).sum::<f64>() / answered as f64)
    };
    let mut subjects: Vec<Value> = by_subject
        .into_iter()
        .map(|(subject_id, bucket)| {
            let n = bucket.scores.len();
            let mean = bucket.scores.iter().sum::<f64>() / n as f64;
            let (early, late, delta) = if n >= 4 {
                let mid = n / 2;
                let early = bucket.scores[..mid].iter().sum::<f64>() / mid as f64;
                let late_n = n - mid;
                let late = bucket.scores[mid..].iter().sum::<f64>() / late_n as f64;
                (Some(early), Some(late), Some((late - early) * 100.0))
            } else {
                (None, None, None)
            };
            json!({
                "subject_id": subject_id,
                "name": bucket.name,
                "answered": n,
                "accuracy": mean,
                "early_accuracy": early,
                "late_accuracy": late,
                "delta_pts": delta,
                "hard_and_correct": bucket.hard_and_correct,
                "band": mastery_band(mean),
            })
        })
        .collect();
    subjects.sort_by(|left, right| {
        let ln = left.get("answered").and_then(|value| value.as_u64()).unwrap_or(0);
        let rn = right.get("answered").and_then(|value| value.as_u64()).unwrap_or(0);
        rn.cmp(&ln)
    });
    subjects.truncate(12);

    let best = subjects.iter().filter_map(|row| {
        let delta = row.get("delta_pts").and_then(|value| value.as_f64())?;
        let name = row.get("name").and_then(|value| value.as_str())?;
        Some((name.to_owned(), delta))
    }).max_by(|left, right| left.1.partial_cmp(&right.1).unwrap_or(std::cmp::Ordering::Equal));

    Ok(json!({
        "headline": quiz_headline(answered, hard_and_correct, comeback_ids.len() as u32, best.as_ref()),
        "answered": answered,
        "accuracy": accuracy,
        "hard_and_correct": hard_and_correct,
        "slow_and_correct": slow_and_correct,
        "unsure_and_correct": unsure_and_correct,
        "marked_hard_and_correct": marked_hard_and_correct,
        "comebacks": comeback_ids.len(),
        "quiz_accuracy": ratio(quiz_sum, quiz_n),
        "test_accuracy": ratio(test_sum, test_n),
        "subjects": subjects,
    }))
}

struct SubjectBucket {
    name: String,
    scores: Vec<f64>,
    hard_and_correct: u32,
}

fn ratio(sum: f64, n: u32) -> Option<f64> {
    if n == 0 {
        None
    } else {
        Some(sum / n as f64)
    }
}

fn mastery_band(accuracy: f64) -> &'static str {
    if accuracy >= 0.85 {
        "strong"
    } else if accuracy >= 0.7 {
        "stable"
    } else if accuracy >= 0.5 {
        "review"
    } else {
        "weak"
    }
}

fn quiz_headline(
    answered: u32,
    hard_and_correct: u32,
    comebacks: u32,
    best: Option<&(String, f64)>,
) -> String {
    if answered == 0 {
        return "Finish a quiz and this reads your attempts: hard cards you still got, slow corrects, and which subject moved.".into();
    }
    let mut parts = Vec::new();
    if hard_and_correct > 0 {
        parts.push(format!(
            "{hard_and_correct} correct answers were on cards the scheduler already ranks as hard"
        ));
    }
    if comebacks > 0 {
        parts.push(format!(
            "{comebacks} questions you missed once, you later got right"
        ));
    }
    if let Some((name, delta)) = best {
        if *delta >= 5.0 {
            parts.push(format!(
                "{name} is up {delta:.0} points from your early answers to your latest"
            ));
        } else if *delta <= -5.0 {
            parts.push(format!(
                "{name} is down {:.0} points from your early answers to your latest",
                delta.abs()
            ));
        }
    }
    if parts.is_empty() {
        return format!("{answered} answers in. Keep going and the hard-card and subject trends show up.");
    }
    format!("{}.", parts.join(". "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use study_core::PointsLedgerEntry;

    #[test]
    fn split_review_row_without_multipliers() {
        let entry = PointsLedgerEntry {
            id: "p1".into(),
            amount: 10,
            reason: LEDGER_REASON_ANSWER.into(),
            attempt_id: Some("a1".into()),
            test_id: None,
            multiplier_breakdown: json!({}),
            created_at: "2026-01-01T00:00:00Z".into(),
        };
        let sessions = HashMap::from([(
            "a1".into(),
            (Some("practice".into()), Some("2026-01-01T00:00:00Z".into())),
        )]);
        let (r, q, g, s, skip) = split_row(&entry, &sessions);
        assert!(!skip);
        assert_eq!(q, 10);
        assert_eq!(r + q + g + s, 10);
        assert_eq!(g, 0);
        assert_eq!(s, 0);
    }
}