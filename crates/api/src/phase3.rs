use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use learning::{
    format_due, is_mastered, knowledge_band, knowledge_score, mastery_status, next_local_midnight,
    readiness_band, readiness_percent, retention_share, stability_band,
};
use serde_json::{json, Value};
use storage::{
    AttemptFact, CardStateRepository, GoldFact, QuestionRepository, ReviewFact, SettingRepository,
    StudySessionRepository, SubjectRepository, TopicFact,
};
use study_core::{
    subject_setting_key, CardState, Question, QuestionFilter, ReviewRating, SessionScope,
    SETTING_DESIRED_RETENTION, SETTING_MAX_INTERVAL,
};

use crate::error::ApiError;
use crate::flags;
use crate::learning_services::get_resolved_settings;
use crate::review_load::stored_model;
use crate::state::AppState;

struct World {
    now: DateTime<Utc>,
    timezone: String,
    good_below: f64,
    cards: Vec<CardState>,
    questions: Vec<Question>,
    attempts: Vec<AttemptFact>,
    logs: Vec<ReviewFact>,
    topics: Vec<TopicFact>,
    gold: Vec<GoldFact>,
}

fn stamp(now: DateTime<Utc>) -> String {
    format_due(now)
}

fn local_date(now: DateTime<Utc>, timezone: &str) -> NaiveDate {
    learning::local_date(now, timezone)
}

fn cutoff(now: DateTime<Utc>, days: i64) -> String {
    stamp(now - Duration::days(days))
}

async fn world(state: &AppState) -> Result<World, ApiError> {
    let resolved = get_resolved_settings(state, None).await?;
    Ok(World {
        now: state.clock.now_utc(),
        timezone: resolved.settings.timezone.clone(),
        good_below: resolved.settings.rating_thresholds.good_below,
        cards: CardStateRepository::list_all(&state.store).await?,
        questions: state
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
            .await?,
        attempts: state.store.attempt_facts().await?,
        logs: state.store.review_facts().await?,
        topics: state.store.topic_facts().await?,
        gold: state.store.gold_facts().await?,
    })
}

fn latest_score(attempts: &[AttemptFact], question_id: &str, until: &str) -> Option<f64> {
    attempts
        .iter()
        .filter(|row| row.question_id == question_id && row.created_at.as_str() <= until)
        .max_by(|left, right| left.created_at.cmp(&right.created_at))
        .map(|row| row.score)
}

fn view_at<'a>(card: &'a CardState, logs: &'a [ReviewFact], until: &str) -> (&'a str, f64) {
    let reviewed = card.last_review.as_deref().unwrap_or("");
    if reviewed.is_empty() || reviewed <= until {
        return (card.state.as_str(), card.stability);
    }
    if let Some(log) = logs
        .iter()
        .filter(|row| row.question_id == card.question_id && row.created_at.as_str() <= until)
        .max_by(|left, right| left.created_at.cmp(&right.created_at))
    {
        return (log.state_after.as_str(), 0.0);
    }
    ("new", 0.0)
}

fn question_map(questions: &[Question]) -> HashMap<&str, &Question> {
    questions.iter().map(|question| (question.id.as_str(), question)).collect()
}

struct MasterySnap {
    mastered: HashSet<String>,
    cards: i64,
}

fn mastery_at(world: &World, subject_id: Option<&str>, until: &str, good_below: f64) -> MasterySnap {
    let questions = question_map(&world.questions);
    let mut mastered = HashSet::new();
    let mut cards = 0i64;
    for card in &world.cards {
        let Some(question) = questions.get(card.question_id.as_str()) else {
            continue;
        };
        if let Some(subject) = subject_id {
            if question.subject_id != subject {
                continue;
            }
        }
        cards += 1;
        let (state_name, stability) = view_at(card, &world.logs, until);
        if is_mastered(
            state_name,
            stability,
            latest_score(&world.attempts, &card.question_id, until),
            good_below,
        ) {
            mastered.insert(card.question_id.clone());
        }
    }
    MasterySnap { mastered, cards }
}

fn mean_attempt(world: &World, subject_id: &str, until: &str, after: Option<&str>) -> Option<f64> {
    let rows: Vec<f64> = world
        .attempts
        .iter()
        .filter(|row| {
            row.subject_id == subject_id
                && row.created_at.as_str() <= until
                && after.is_none_or(|start| row.created_at.as_str() > start)
        })
        .map(|row| row.score)
        .collect();
    if rows.is_empty() {
        None
    } else {
        Some(rows.iter().sum::<f64>() / rows.len() as f64)
    }
}

fn gold_accuracy(world: &World, subject_id: Option<&str>, until: &str) -> Option<f64> {
    let gold_ids: HashSet<&str> = world
        .gold
        .iter()
        .filter(|row| {
            row.is_gold
                && subject_id.is_none_or(|subject| row.subject_id == subject)
                && row.gold_at.as_deref().is_some_and(|at| at <= until)
        })
        .map(|row| row.id.as_str())
        .collect();
    let scores: Vec<f64> = world
        .attempts
        .iter()
        .filter(|row| gold_ids.contains(row.question_id.as_str()) && row.created_at.as_str() <= until)
        .map(|row| row.score)
        .collect();
    if scores.is_empty() {
        None
    } else {
        Some(scores.iter().sum::<f64>() / scores.len() as f64)
    }
}

fn score_inputs(world: &World, until: &str) -> (Option<f64>, Option<f64>, Option<f64>) {
    let rows: Vec<f64> = world
        .attempts
        .iter()
        .filter(|row| row.created_at.as_str() <= until && row.created_at.as_str() > cutoff(world.now, 30).as_str())
        .map(|row| row.score)
        .collect();
    let accuracy = if rows.is_empty() {
        None
    } else {
        Some(rows.iter().sum::<f64>() / rows.len() as f64)
    };
    let snap = mastery_at(world, None, until, world.good_below);
    let mastery = if snap.cards == 0 {
        None
    } else {
        Some(snap.mastered.len() as f64 / snap.cards as f64)
    };
    (accuracy, mastery, gold_accuracy(world, None, until))
}

pub async fn burst_question_ids(state: &AppState, scope: &serde_json::Value, subject_id: &str) -> Result<Option<Vec<String>>, ApiError> {
    if !flags::enabled(state, "flashcard_ratings").await {
        return Ok(None);
    }
    let parsed: SessionScope = serde_json::from_value(scope.clone()).unwrap_or(SessionScope {
        source_ids: Vec::new(),
        topic_ids: Vec::new(),
        question_ids: Vec::new(),
    });
    if parsed.question_ids.is_empty() {
        return Ok(None);
    }
    let mut ids = Vec::new();
    for id in parsed.question_ids {
        let Some(question) = state.store.get_question(&id).await? else {
            continue;
        };
        if question.subject_id == subject_id {
            ids.push(id);
        }
    }
    Ok(Some(ids))
}

pub async fn validate_question_ids(state: &AppState, subject_id: &str, ids: &[String]) -> Result<(), ApiError> {
    if !flags::enabled(state, "flashcard_ratings").await || ids.is_empty() {
        return Ok(());
    }
    for id in ids {
        let Some(question) = state.store.get_question(id).await? else {
            return Err(ApiError::Invalid("invalid"));
        };
        if question.subject_id != subject_id {
            return Err(ApiError::Invalid("invalid"));
        }
    }
    Ok(())
}

pub async fn preview(state: &AppState, session_id: &str, question_id: &str) -> Result<Value, ApiError> {
    if !flags::enabled(state, "flashcard_ratings").await {
        return Err(ApiError::NotFound);
    }
    let session = state.store.get_session(session_id).await?.ok_or(ApiError::NotFound)?;
    let question = state.store.get_question(question_id).await?.ok_or(ApiError::NotFound)?;
    let links = state.store.list_session_questions(session_id).await?;
    let scope: SessionScope = serde_json::from_value(session.scope.clone()).unwrap_or(SessionScope {
        source_ids: Vec::new(),
        topic_ids: Vec::new(),
        question_ids: Vec::new(),
    });
    let linked = links.iter().any(|link| link.question_id == question_id);
    let scoped = scope.question_ids.iter().any(|id| id == question_id);
    let subject_ok = scope.question_ids.is_empty() && question.subject_id == session.subject_id;
    if !linked && !scoped && !subject_ok {
        return Err(ApiError::NotFound);
    }
    let resolved = get_resolved_settings(state, Some(&session.subject_id)).await?;
    let prior = state.store.get_by_question(question_id).await?;
    let (weights, max_interval) = if flags::enabled(state, "fsrs_model").await {
        stored_model(state, Some(session.subject_id.as_str())).await?
    } else {
        (None, None)
    };
    let mut intervals = serde_json::Map::new();
    for rating in [ReviewRating::Again, ReviewRating::Hard, ReviewRating::Good, ReviewRating::Easy] {
        let outcome = state
            .scheduler
            .schedule_model(
                prior.as_ref(),
                rating,
                state.clock.now_utc(),
                resolved.settings.desired_retention,
                weights.as_ref(),
                max_interval,
            )
            .map_err(|_| ApiError::Invalid("invalid card timestamp"))?;
        intervals.insert(
            rating.as_str().into(),
            json!(outcome.scheduled_days.round().max(0.0) as i64),
        );
    }
    Ok(json!({ "question_id": question_id, "intervals": intervals }))
}

pub async fn bury(state: &AppState, question_id: &str) -> Result<Value, ApiError> {
    if !flags::enabled(state, "flashcard_ratings").await {
        return Err(ApiError::NotFound);
    }
    if state.store.get_question(question_id).await?.is_none() {
        return Err(ApiError::NotFound);
    }
    let resolved = get_resolved_settings(state, None).await?;
    let until = next_local_midnight(state.clock.now_utc(), &resolved.settings.timezone);
    let buried_until = stamp(until);
    state.store.bury_card(question_id, &buried_until).await?;
    Ok(json!({ "question_id": question_id, "buried_until": buried_until }))
}

pub async fn clear_override(state: &AppState, subject_id: &str) -> Result<Value, ApiError> {
    if !flags::enabled(state, "exam_plan").await {
        return Err(ApiError::NotFound);
    }
    if state.store.get_subject(subject_id).await?.is_none() {
        return Err(ApiError::NotFound);
    }
    for key in [
        subject_setting_key(subject_id, SETTING_DESIRED_RETENTION),
        subject_setting_key(subject_id, SETTING_MAX_INTERVAL),
    ] {
        if let Some(row) = state.store.find_setting_by_key(&key).await? {
            state.store.delete_setting(&row.id).await?;
        }
    }
    let resolved = get_resolved_settings(state, Some(subject_id)).await?;
    crate::review_load::project_settings(state, Some(subject_id), resolved).await
}

pub async fn apply_exam_on(state: &AppState, subject_id: &str, value: &Value) -> Result<(), ApiError> {
    if !flags::enabled(state, "exam_plan").await || value.get("exam_on").is_none() {
        return Ok(());
    }
    let exam_on = match value.get("exam_on") {
        Some(Value::Null) => None,
        Some(Value::String(text)) => {
            if NaiveDate::parse_from_str(text, "%Y-%m-%d").is_err() {
                return Err(ApiError::Invalid("invalid"));
            }
            Some(text.clone())
        }
        _ => return Err(ApiError::Invalid("invalid")),
    };
    state.store.set_exam_on(subject_id, exam_on).await?;
    Ok(())
}

pub async fn upcoming(state: &AppState, subject_id: Option<&str>) -> Result<Value, ApiError> {
    if !flags::enabled(state, "exam_plan").await {
        return Err(ApiError::NotFound);
    }
    let world = world(state).await?;
    let dates = state.store.exam_dates().await?;
    let today = local_date(world.now, &world.timezone);
    let chosen = if let Some(id) = subject_id {
        if state.store.get_subject(id).await?.is_none() {
            return Err(ApiError::NotFound);
        }
        Some(id.to_owned())
    } else {
        let mut dated: Vec<(String, NaiveDate)> = dates
            .iter()
            .filter_map(|(id, raw)| {
                let raw = raw.as_deref()?;
                let date = NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()?;
                Some((id.clone(), date))
            })
            .collect();
        dated.sort_by_key(|(_, date)| *date);
        dated
            .iter()
            .find(|(_, date)| *date >= today)
            .or_else(|| dated.first())
            .map(|(id, _)| id.clone())
    };
    let Some(subject) = chosen else {
        return Ok(json!({
            "subject_id": null,
            "exam_on": null,
            "days_until": null,
            "readiness": 0,
            "readiness_delta": 0,
            "band": "building",
            "target": 90
        }));
    };
    let exam_on = dates
        .iter()
        .find(|(id, _)| id == &subject)
        .and_then(|(_, date)| date.clone());
    let days_until = exam_on.as_deref().and_then(|raw| {
        let date = NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()?;
        Some((date - today).num_days())
    });
    let resolved = get_resolved_settings(state, Some(&subject)).await?;
    let now_s = stamp(world.now);
    let past = cutoff(world.now, 30);
    let readiness = readiness_for(&world, &subject, &now_s, Some(&past), resolved.settings.rating_thresholds.good_below);
    let previous = readiness_for(&world, &subject, &past, None, resolved.settings.rating_thresholds.good_below);
    let target = (resolved.settings.desired_retention * 100.0).round() as i64;
    Ok(json!({
        "subject_id": subject,
        "exam_on": exam_on,
        "days_until": days_until,
        "readiness": readiness,
        "readiness_delta": readiness - previous,
        "band": readiness_band(readiness),
        "target": target
    }))
}

fn readiness_for(world: &World, subject_id: &str, until: &str, after: Option<&str>, good_below: f64) -> i32 {
    let attempt = mean_attempt(world, subject_id, until, after).map(|value| value * 100.0);
    let snap = mastery_at(world, Some(subject_id), until, good_below);
    let mastery = if snap.cards == 0 {
        None
    } else {
        Some(100.0 * snap.mastered.len() as f64 / snap.cards as f64)
    };
    readiness_percent(attempt, mastery)
}

pub async fn concepts(state: &AppState, subject_id: Option<&str>) -> Result<Value, ApiError> {
    if !flags::enabled(state, "curriculum").await {
        return Err(ApiError::NotFound);
    }
    let world = world(state).await?;
    let until = stamp(world.now);
    let mut mastered = 0i64;
    let mut total = 0i64;
    for topic in &world.topics {
        if subject_id.is_some_and(|id| topic.subject_id != id) {
            continue;
        }
        total += 1;
        if topic_mastered(&world, &topic.id, &until) {
            mastered += 1;
        }
    }
    Ok(json!({ "mastered": mastered, "total": total }))
}

fn topic_cards<'a>(world: &'a World, topic_id: &str) -> Vec<&'a CardState> {
    let questions = question_map(&world.questions);
    world
        .cards
        .iter()
        .filter(|card| {
            questions
                .get(card.question_id.as_str())
                .and_then(|question| question.topic_id.as_deref())
                == Some(topic_id)
        })
        .collect()
}

fn topic_mastered(world: &World, topic_id: &str, until: &str) -> bool {
    let cards = topic_cards(world, topic_id);
    !cards.is_empty()
        && cards.iter().all(|card| {
            let (state_name, stability) = view_at(card, &world.logs, until);
            is_mastered(
                state_name,
                stability,
                latest_score(&world.attempts, &card.question_id, until),
                world.good_below,
            )
        })
}

pub async fn syllabus(state: &AppState, subject_id: &str, lapses_only: bool) -> Result<Value, ApiError> {
    if !flags::enabled(state, "curriculum").await {
        return Err(ApiError::NotFound);
    }
    let subject = state.store.get_subject(subject_id).await?.ok_or(ApiError::NotFound)?;
    let world = world(state).await?;
    let until = stamp(world.now);
    let mut modules = Vec::new();
    let mut total_topics = 0i64;
    let mut covered_topics = 0i64;
    for topic in world.topics.iter().filter(|topic| topic.subject_id == subject_id) {
        total_topics += 1;
        let cards = topic_cards(&world, &topic.id);
        if !cards.is_empty() {
            covered_topics += 1;
        }
        let mastered = cards
            .iter()
            .filter(|card| {
                let (state_name, stability) = view_at(card, &world.logs, &until);
                is_mastered(
                    state_name,
                    stability,
                    latest_score(&world.attempts, &card.question_id, &until),
                    world.good_below,
                )
            })
            .count();
        let card_count = cards.len() as i64;
        let mastery_pct = if card_count == 0 {
            0
        } else {
            ((100.0 * mastered as f64 / card_count as f64).round()) as i64
        };
        let mean = if cards.is_empty() {
            None
        } else {
            Some(cards.iter().map(|card| card.stability).sum::<f64>() / cards.len() as f64)
        };
        let lapse_count: i64 = cards.iter().map(|card| i64::from(card.lapses)).sum();
        if lapses_only && lapse_count == 0 {
            continue;
        }
        modules.push(json!({
            "id": topic.id,
            "title": topic.title,
            "parent_id": topic.parent_id,
            "position": topic.position,
            "is_core": topic.is_core,
            "card_count": card_count,
            "mastered_count": mastered,
            "mastery_pct": mastery_pct,
            "status": mastery_status(mastery_pct as i32, card_count),
            "stability_band": stability_band(mean),
            "lapse_count": lapse_count
        }));
    }
    Ok(json!({
        "subject_id": subject_id,
        "category": subject.category,
        "covered_topics": covered_topics,
        "total_topics": total_topics,
        "modules": modules
    }))
}

fn chapter_id(world: &World, subject_id: &str, until: &str) -> Option<String> {
    let topics: Vec<&TopicFact> = world.topics.iter().filter(|topic| topic.subject_id == subject_id).collect();
    let mut last = None;
    for topic in &topics {
        last = Some(topic.id.clone());
        let cards = topic_cards(world, &topic.id);
        let mastered = cards
            .iter()
            .filter(|card| {
                let (state_name, stability) = view_at(card, &world.logs, until);
                is_mastered(
                    state_name,
                    stability,
                    latest_score(&world.attempts, &card.question_id, until),
                    world.good_below,
                )
            })
            .count();
        let pct = if cards.is_empty() {
            0
        } else {
            ((100.0 * mastered as f64 / cards.len() as f64).round()) as i32
        };
        if pct < 80 {
            return Some(topic.id.clone());
        }
    }
    last
}

pub async fn progress(state: &AppState, subject_id: &str) -> Result<Value, ApiError> {
    if !flags::enabled(state, "curriculum").await {
        return Err(ApiError::NotFound);
    }
    let subject = state.store.get_subject(subject_id).await?.ok_or(ApiError::NotFound)?;
    let world = world(state).await?;
    let until = stamp(world.now);
    let snap = mastery_at(&world, Some(subject_id), &until, world.good_below);
    let completion = if snap.cards == 0 {
        0
    } else {
        ((100.0 * snap.mastered.len() as f64 / snap.cards as f64).round()) as i64
    };
    let chapter = chapter_id(&world, subject_id, &until);
    let title = chapter.as_ref().and_then(|id| {
        world.topics.iter().find(|topic| &topic.id == id).map(|topic| topic.title.clone())
    });
    let last_attempt = world
        .attempts
        .iter()
        .filter(|row| row.subject_id == subject_id)
        .map(|row| row.created_at.clone())
        .max();
    let question_ids: HashSet<&str> = world
        .questions
        .iter()
        .filter(|question| question.subject_id == subject_id)
        .map(|question| question.id.as_str())
        .collect();
    let last_review = world
        .logs
        .iter()
        .filter(|row| question_ids.contains(row.question_id.as_str()))
        .map(|row| row.created_at.clone())
        .max();
    let last_studied_at = match (last_attempt, last_review) {
        (Some(left), Some(right)) => Some(left.max(right)),
        (Some(left), None) => Some(left),
        (None, Some(right)) => Some(right),
        (None, None) => None,
    };
    Ok(json!({
        "subject_id": subject_id,
        "category": subject.category,
        "chapter_id": chapter,
        "chapter_title": title,
        "completion_pct": completion,
        "mastered_count": snap.mastered.len(),
        "card_count": snap.cards,
        "note_count": state.store.source_count(subject_id).await?,
        "last_studied_at": last_studied_at
    }))
}

pub async fn resume(state: &AppState, subject_id: &str) -> Result<Value, ApiError> {
    if !flags::enabled(state, "curriculum").await {
        return Err(ApiError::NotFound);
    }
    if state.store.get_subject(subject_id).await?.is_none() {
        return Err(ApiError::NotFound);
    }
    let body = progress(state, subject_id).await?;
    let topic_ids = body
        .get("chapter_id")
        .and_then(|value| value.as_str())
        .map(|id| vec![id.to_owned()])
        .unwrap_or_default();
    Ok(json!({ "subject_id": subject_id, "topic_ids": topic_ids }))
}

pub async fn retention(state: &AppState) -> Result<Value, ApiError> {
    if !flags::enabled(state, "retention_series").await {
        return Err(ApiError::NotFound);
    }
    let world = world(state).await?;
    let resolved = get_resolved_settings(state, None).await?;
    let latest = latest_ratings(&world.logs, None);
    let past = latest_ratings(&world.logs, Some(cutoff(world.now, 30).as_str()));
    let retention = retention_share(&latest);
    let previous = if world.logs.iter().any(|row| row.created_at.as_str() <= cutoff(world.now, 30).as_str()) {
        retention_share(&past)
    } else {
        0.0
    };
    let buckets = [1.0, 3.0, 7.0, 14.0, 30.0];
    let mut by_elapsed_day = Vec::new();
    for day in buckets {
        let ratings = latest_elapsed(&world.logs, day);
        if ratings.is_empty() {
            continue;
        }
        by_elapsed_day.push(json!({ "elapsed_days": day as i64, "retention": retention_share(&ratings) }));
    }
    Ok(json!({
        "retention": retention,
        "retention_delta": retention - previous,
        "desired_retention": resolved.settings.desired_retention,
        "by_elapsed_day": by_elapsed_day
    }))
}

fn latest_ratings(logs: &[ReviewFact], until: Option<&str>) -> Vec<String> {
    let mut best: HashMap<&str, &ReviewFact> = HashMap::new();
    for log in logs {
        if until.is_some_and(|end| log.created_at.as_str() > end) {
            continue;
        }
        best.entry(log.question_id.as_str())
            .and_modify(|current| {
                if log.created_at > current.created_at {
                    *current = log;
                }
            })
            .or_insert(log);
    }
    best.into_values().map(|log| log.rating.clone()).collect()
}

fn latest_elapsed(logs: &[ReviewFact], day: f64) -> Vec<String> {
    let mut best: HashMap<&str, &ReviewFact> = HashMap::new();
    for log in logs {
        best.entry(log.question_id.as_str())
            .and_modify(|current| {
                if log.created_at > current.created_at {
                    *current = log;
                }
            })
            .or_insert(log);
    }
    best.into_values()
        .filter(|log| (log.elapsed_days - day).abs() < 0.5)
        .map(|log| log.rating.clone())
        .collect()
}

pub async fn deck(state: &AppState, subject_id: Option<&str>) -> Result<Value, ApiError> {
    if !flags::enabled(state, "deck_export").await {
        return Err(ApiError::NotFound);
    }
    if let Some(id) = subject_id {
        if state.store.get_subject(id).await?.is_none() {
            return Err(ApiError::NotFound);
        }
    }
    let questions = state
        .store
        .list_questions(QuestionFilter {
            subject_id: subject_id.map(str::to_owned),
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
    let cards = CardStateRepository::list_all(&state.store).await?;
    let mut rows = Vec::new();
    for question in questions {
        let card = cards.iter().find(|card| card.question_id == question.id);
        rows.push(json!({
            "question_id": question.id,
            "stem": question.stem,
            "state": card.map(|card| card.state.clone()),
            "due": card.map(|card| card.due.clone()),
            "stability": card.map(|card| card.stability)
        }));
    }
    rows.sort_by(|left, right| left["question_id"].as_str().cmp(&right["question_id"].as_str()));
    Ok(json!({
        "exported_at": state.store.clock().now_rfc3339(),
        "subject_id": subject_id,
        "cards": rows
    }))
}

pub async fn decorate_dashboard(state: &AppState, value: &mut Value) -> Result<(), ApiError> {
    let object = value.as_object_mut().ok_or(ApiError::Invalid("invalid"))?;
    let curriculum = flags::enabled(state, "curriculum").await;
    let gold = flags::enabled(state, "gold_stats").await;
    let knowledge = flags::enabled(state, "knowledge_score").await;
    if !curriculum && !gold && !knowledge {
        return Ok(());
    }
    let world = world(state).await?;
    let until = stamp(world.now);
    if curriculum {
        let now_snap = mastery_at(&world, None, &until, world.good_below);
        let then_snap = mastery_at(&world, None, &cutoff(world.now, 7), world.good_below);
        let mean = if now_snap.mastered.is_empty() {
            0.0
        } else {
            let total: f64 = world
                .cards
                .iter()
                .filter(|card| now_snap.mastered.contains(&card.question_id))
                .map(|card| card.stability)
                .sum();
            total / now_snap.mastered.len() as f64
        };
        let stability_pct = ((100.0 * mean / 21.0).round() as i64).clamp(0, 100);
        object.insert("mastered_count".into(), json!(now_snap.mastered.len()));
        object.insert(
            "mastered_delta".into(),
            json!(now_snap.mastered.len() as i64 - then_snap.mastered.len() as i64),
        );
        object.insert("stability_pct".into(), json!(stability_pct));
        object.insert("weakest_topics".into(), json!(weak_topics(&world, &until)));
    }
    if gold {
        let count = world.gold.iter().filter(|row| row.is_gold).count();
        let week = cutoff(world.now, 7);
        let prior = world
            .gold
            .iter()
            .filter(|row| row.is_gold && row.gold_at.as_deref().is_some_and(|at| at < week.as_str()))
            .count();
        object.insert("gold_count".into(), json!(count));
        object.insert("gold_delta".into(), json!(count as i64 - prior as i64));
        object.insert("gold_accuracy".into(), json!(gold_accuracy(&world, None, &until)));
    }
    if knowledge {
        let (accuracy, mastery, gold_value) = score_inputs(&world, &until);
        let score = knowledge_score(accuracy, mastery, gold_value);
        let past_until = cutoff(world.now, 7);
        let (past_accuracy, past_mastery, past_gold) = score_inputs_until(&world, &past_until);
        let past = knowledge_score(past_accuracy, past_mastery, past_gold);
        object.insert("knowledge_score".into(), json!(score));
        object.insert("knowledge_score_delta".into(), json!(score as i64 - past as i64));
        object.insert("knowledge_band".into(), json!(knowledge_band(score)));
    }
    Ok(())
}

fn score_inputs_until(world: &World, until: &str) -> (Option<f64>, Option<f64>, Option<f64>) {
    let start = stamp(world.now - Duration::days(37));
    let rows: Vec<f64> = world
        .attempts
        .iter()
        .filter(|row| row.created_at.as_str() <= until && row.created_at.as_str() > start.as_str())
        .map(|row| row.score)
        .collect();
    let accuracy = if rows.is_empty() {
        None
    } else {
        Some(rows.iter().sum::<f64>() / rows.len() as f64)
    };
    let snap = mastery_at(world, None, until, world.good_below);
    let mastery = if snap.cards == 0 {
        None
    } else {
        Some(snap.mastered.len() as f64 / snap.cards as f64)
    };
    (accuracy, mastery, gold_accuracy(world, None, until))
}

pub async fn weak_topic_ids(state: &AppState, subject_id: &str) -> Result<Vec<String>, ApiError> {
    if !flags::enabled(state, "curriculum").await {
        return Ok(Vec::new());
    }
    let world = world(state).await?;
    let until = stamp(world.now);
    Ok(weak_topics(&world, &until)
        .into_iter()
        .filter_map(|row| {
            let id = row.get("id")?.as_str()?.to_owned();
            let subject = row.get("subject_id")?.as_str()?;
            (subject == subject_id).then_some(id)
        })
        .collect())
}

fn weak_topics(world: &World, until: &str) -> Vec<Value> {
    let mut rows = Vec::new();
    for topic in &world.topics {
        let cards = topic_cards(world, &topic.id);
        if cards.is_empty() {
            continue;
        }
        let scores: Vec<f64> = world
            .attempts
            .iter()
            .filter(|row| {
                row.topic_id.as_deref() == Some(topic.id.as_str())
                    && row.created_at.as_str() <= until
                    && row.created_at.as_str() > cutoff(world.now, 30).as_str()
            })
            .map(|row| row.score)
            .collect();
        let recent = if scores.is_empty() {
            0.0
        } else {
            scores.iter().sum::<f64>() / scores.len() as f64
        };
        let due = cards
            .iter()
            .filter(|card| card.due.as_str() <= until)
            .count() as u32;
        rows.push((recent, due, topic));
    }
    rows.sort_by(|left, right| {
        left.0
            .partial_cmp(&right.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(right.1.cmp(&left.1))
    });
    rows.into_iter()
        .take(5)
        .map(|(recent, due, topic)| {
            json!({
                "id": topic.id,
                "subject_id": topic.subject_id,
                "label": topic.title,
                "kind": "topic",
                "retention_estimate": 0.0,
                "recent_accuracy": recent,
                "due_count": due
            })
        })
        .collect()
}

pub async fn decorate_subject(state: &AppState, value: &mut Value, subject_id: &str) -> Result<(), ApiError> {
    let exam = flags::enabled(state, "exam_plan").await;
    let curriculum = flags::enabled(state, "curriculum").await;
    let gold = flags::enabled(state, "gold_stats").await;
    if !exam && !curriculum && !gold {
        return Ok(());
    }
    let Some(object) = value.as_object_mut() else {
        return Ok(());
    };
    if exam {
        let dates = state.store.exam_dates().await?;
        let exam_on = dates.into_iter().find(|(id, _)| id == subject_id).and_then(|(_, date)| date);
        object.insert("exam_on".into(), json!(exam_on));
    }
    if curriculum || gold {
        let world = world(state).await?;
        let until = stamp(world.now);
        if curriculum {
            let now_snap = mastery_at(&world, Some(subject_id), &until, world.good_below);
            let then_snap = mastery_at(&world, Some(subject_id), &cutoff(world.now, 30), world.good_below);
            let pct = if now_snap.cards == 0 {
                0
            } else {
                ((100.0 * now_snap.mastered.len() as f64 / now_snap.cards as f64).round()) as i64
            };
            let then_pct = if then_snap.cards == 0 {
                0
            } else {
                ((100.0 * then_snap.mastered.len() as f64 / then_snap.cards as f64).round()) as i64
            };
            object.insert("mastery_pct".into(), json!(pct));
            object.insert("mastery_delta".into(), json!(pct - then_pct));
            object.insert("mastered_count".into(), json!(now_snap.mastered.len()));
            object.insert("card_count".into(), json!(now_snap.cards));
        }
        if gold {
            object.insert(
                "gold_accuracy".into(),
                json!(gold_accuracy(&world, Some(subject_id), &until)),
            );
        }
    }
    Ok(())
}

pub async fn decorate_activity(state: &AppState, rows: &mut Value) -> Result<(), ApiError> {
    if !flags::enabled(state, "retention_series").await {
        return Ok(());
    }
    let Some(list) = rows.as_array_mut() else {
        return Ok(());
    };
    let world = world(state).await?;
    for row in list {
        let Some(date) = row.get("date").and_then(|value| value.as_str()).map(str::to_owned) else {
            continue;
        };
        let day_logs: Vec<&ReviewFact> = world
            .logs
            .iter()
            .filter(|log| local_date_of(&log.created_at, &world.timezone).as_deref() == Some(date.as_str()))
            .collect();
        let retention = if day_logs.is_empty() {
            Value::Null
        } else {
            let ratings = latest_ratings(
                &day_logs.into_iter().cloned().collect::<Vec<_>>(),
                None,
            );
            json!(retention_share(&ratings))
        };
        let end = format!("{date}T23:59:59Z");
        let start = format!("{date}T00:00:00Z");
        let mastered_now = mastery_at(&world, None, &end, world.good_below);
        let mut cards_mastered = 0i64;
        for id in &mastered_now.mastered {
            let Some(card) = world.cards.iter().find(|card| &card.question_id == id) else {
                continue;
            };
            let reviewed = card.last_review.as_deref().unwrap_or("");
            if local_date_of(reviewed, &world.timezone).as_deref() != Some(date.as_str()) {
                continue;
            }
            let before = mastery_at(&world, None, &start, world.good_below);
            if !before.mastered.contains(id) {
                cards_mastered += 1;
            }
        }
        if let Some(object) = row.as_object_mut() {
            object.insert("retention".into(), retention);
            object.insert("cards_mastered".into(), json!(cards_mastered));
        }
    }
    Ok(())
}

pub(crate) fn local_date_of(raw: &str, timezone: &str) -> Option<String> {
    let parsed = DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|value| value.with_timezone(&Utc))
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%SZ")
                .ok()
                .map(|value| DateTime::<Utc>::from_naive_utc_and_offset(value, Utc))
        })?;
    Some(local_date(parsed, timezone).format("%Y-%m-%d").to_string())
}
