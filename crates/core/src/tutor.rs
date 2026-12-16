//! Pure tutor state machine. No I/O. No `Utc::now()` — callers pass `Clock` or instants.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::tz;
use crate::Clock;

// ─── Config / provenance ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorProvenance {
    FromSource,
    Supplemented,
}

impl TutorProvenance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FromSource => "from_source",
            Self::Supplemented => "supplemented",
        }
    }

    pub fn may_propose_gold(self) -> bool {
        !matches!(self, Self::Supplemented)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TutorSettings {
    pub chunk_words: u32,
    pub check_every_n_chunks: u32,
    pub max_reteach: u32,
    pub max_depth: u32,
    pub application_question_threshold: f64,
    pub daily_points_cap: i32,
    pub session_credit_cap: i32,
    pub idle_days: u32,
}

impl Default for TutorSettings {
    fn default() -> Self {
        Self {
            chunk_words: 125,
            check_every_n_chunks: 3,
            max_reteach: 2,
            max_depth: 3,
            application_question_threshold: 0.7,
            daily_points_cap: 75,
            session_credit_cap: 25,
            idle_days: 7,
        }
    }
}

impl TutorSettings {
    pub fn normalized(self) -> Result<Self, &'static str> {
        let chunk_words = self.chunk_words.clamp(100, 150);
        let check_every_n_chunks = self.check_every_n_chunks.clamp(2, 3);
        if self.max_reteach == 0 {
            return Err("max_reteach must be >= 1");
        }
        if self.max_depth == 0 {
            return Err("max_depth must be >= 1");
        }
        if !(0.0..=1.0).contains(&self.application_question_threshold) {
            return Err("application_question_threshold must be 0..=1");
        }
        if self.daily_points_cap < 0 {
            return Err("daily_points_cap must be >= 0");
        }
        if self.session_credit_cap < 0 {
            return Err("session_credit_cap must be >= 0");
        }
        if self.idle_days == 0 {
            return Err("idle_days must be >= 1");
        }
        Ok(Self {
            chunk_words,
            check_every_n_chunks,
            max_reteach: self.max_reteach,
            max_depth: self.max_depth,
            application_question_threshold: self.application_question_threshold,
            daily_points_cap: self.daily_points_cap,
            session_credit_cap: self.session_credit_cap,
            idle_days: self.idle_days,
        })
    }
}

pub const SETTING_TUTOR_CHUNK_WORDS: &str = "learning_tutor_chunk_words";
pub const SETTING_TUTOR_CHECK_EVERY: &str = "learning_tutor_check_every";
pub const SETTING_TUTOR_MAX_RETEACH: &str = "learning_tutor_max_reteach";
pub const SETTING_TUTOR_MAX_DEPTH: &str = "learning_tutor_max_depth";
pub const SETTING_TUTOR_APPLICATION_THRESHOLD: &str = "learning_tutor_application_threshold";
pub const SETTING_TUTOR_DAILY_POINTS_CAP: &str = "learning_tutor_daily_points_cap";
pub const SETTING_TUTOR_SESSION_CREDIT_CAP: &str = "learning_tutor_session_credit_cap";
pub const SETTING_TUTOR_IDLE_DAYS: &str = "learning_tutor_idle_days";

pub const TUTOR_LAZY_BATCH_SIZE: usize = 50;
pub const TUTOR_MESSAGE_RETENTION_DAYS: i64 = 30;
pub const ATTEMPT_SOURCE_TUTOR: &str = "tutor";

// ─── Covers index / points clip / idle / gold ────────────────────────────────

/// `covers_index = (S - k) + (checks_served_before mod (k - 1))`. Newest chunk excluded.
pub fn covers_index(chunks_seen: u32, k: u32, checks_served_before: u32) -> usize {
    debug_assert!(k >= 2);
    debug_assert!(chunks_seen >= k);
    let base = chunks_seen - k;
    let rot = checks_served_before % (k - 1);
    (base + rot) as usize
}

/// Partial clip to remaining daily cap. At or over cap → 0.
pub fn clip_tutor_points(computed: i32, awarded_today: i32, cap: i32) -> i32 {
    let remaining = cap - awarded_today;
    if remaining <= 0 {
        0
    } else {
        computed.min(remaining).max(0)
    }
}

pub fn inherit_question_provenance(chunk: TutorProvenance) -> TutorProvenance {
    chunk
}

/// `ended_at` = local midnight of `local_date(last_activity) + idle_days` (not "now").
pub fn idle_ended_at(last_activity: DateTime<Utc>, idle_days: u32, timezone: &str) -> DateTime<Utc> {
    let zone = tz::resolve(timezone).zone;
    let local = zone.local_date(last_activity);
    let end_day = local + Duration::days(i64::from(idle_days));
    zone.day_start_utc(end_day)
}

pub fn is_idle(
    now: DateTime<Utc>,
    last_activity: DateTime<Utc>,
    idle_days: u32,
    timezone: &str,
) -> bool {
    let zone = tz::resolve(timezone).zone;
    let today = zone.local_date(now);
    let last = zone.local_date(last_activity);
    (today - last).num_days() >= i64::from(idle_days)
}

pub fn messages_prune_due(
    now: DateTime<Utc>,
    ended_at: DateTime<Utc>,
    timezone: &str,
) -> bool {
    let zone = tz::resolve(timezone).zone;
    let today = zone.local_date(now);
    let end_day = zone.local_date(ended_at);
    (today - end_day).num_days() >= TUTOR_MESSAGE_RETENTION_DAYS
}

pub fn local_day_bounds(
    now: DateTime<Utc>,
    timezone: &str,
) -> (DateTime<Utc>, NaiveDate) {
    let zone = tz::resolve(timezone).zone;
    let day = zone.local_date(now);
    (zone.day_start_utc(day), day)
}

// ─── Machine state ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutlineChunk {
    pub id: String,
    pub provenance: TutorProvenance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingCheck {
    pub covers_chunk_id: String,
    pub provenance: TutorProvenance,
    pub is_reteach_followup: bool,
    #[serde(default)]
    pub question_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TutorPhase {
    Teaching,
    PendingCheck,
    GatePassed,
    GateFailed,
    TopicDone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TutorRunState {
    pub run_id: String,
    pub outline: Vec<OutlineChunk>,
    pub chunks_seen: u32,
    pub depth_reached: u32,
    pub confusion_count: u32,
    pub last_check_score: Option<f64>,
    pub latest_score_by_chunk: BTreeMap<String, f64>,
    pub chunks_since_check: u32,
    pub reteach_counts: BTreeMap<String, u32>,
    pub checks_served: u32,
    pub current_outline_index: usize,
    pub pending_check: Option<PendingCheck>,
    pub phase: TutorPhase,
    /// Topic-level flag (survives run reset when starting a new run).
    pub needs_review: bool,
    #[serde(default)]
    pub application_question_id: Option<String>,
    /// Outline ids whose lesson has been generated or refreshed in this run.
    #[serde(default)]
    pub lessons_prepared: Vec<String>,
}

impl TutorRunState {
    pub fn new(run_id: String, outline: Vec<OutlineChunk>, needs_review: bool) -> Self {
        Self {
            run_id,
            outline,
            chunks_seen: 0,
            depth_reached: 0,
            confusion_count: 0,
            last_check_score: None,
            latest_score_by_chunk: BTreeMap::new(),
            chunks_since_check: 0,
            reteach_counts: BTreeMap::new(),
            checks_served: 0,
            current_outline_index: 0,
            pending_check: None,
            phase: TutorPhase::Teaching,
            needs_review,
            application_question_id: None,
            lessons_prepared: Vec::new(),
        }
    }

    pub fn current_chunk_id(&self) -> Option<&str> {
        self.outline
            .get(self.current_outline_index)
            .map(|c| c.id.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TutorSessionState {
    pub step: u64,
    pub last_action_id: Option<String>,
    pub last_effects: Vec<TutorEffect>,
    pub run: TutorRunState,
    pub last_activity_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    #[serde(default = "template_mode")]
    pub model_mode: String,
    /// Topics whose source passages this lesson includes. Empty on older sessions.
    #[serde(default)]
    pub scope_topic_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TutorEffect {
    ServeChunk {
        outline_index: usize,
        chunk_id: String,
        provenance: TutorProvenance,
        depth: u32,
    },
    ServeCheck {
        covers_chunk_id: String,
        provenance: TutorProvenance,
        is_reteach_followup: bool,
    },
    RecordSkipScore {
        covers_chunk_id: String,
        score: f64,
    },
    RecordAttempt {
        covers_chunk_id: String,
        score: f64,
        provenance: TutorProvenance,
        source: String,
        run_id: String,
        schedule_cap_good: bool,
    },
    ReteachChunk {
        chunk_id: String,
        provenance: TutorProvenance,
    },
    SuggestMoveOn {
        chunk_id: String,
    },
    GatePassed {
        mean_check: Option<f64>,
    },
    GateFailed {
        mean_check: f64,
        needs_review: bool,
    },
    TopicDone,
    NoOp,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TutorAction {
    GotIt {
        action_id: String,
        expected_step: u64,
    },
    GoDeeper {
        action_id: String,
        expected_step: u64,
    },
    ExplainDifferently {
        action_id: String,
        expected_step: u64,
    },
    SkipCheck {
        action_id: String,
        expected_step: u64,
    },
    AnswerCheck {
        action_id: String,
        expected_step: u64,
        score: f64,
    },
    SkipTopic {
        action_id: String,
        expected_step: u64,
    },
    /// Grade the application question after a passing gate. Not a reteach check.
    CompleteApplication {
        action_id: String,
        expected_step: u64,
        score: f64,
    },
    /// Start a fresh run on the same topic (keeps `needs_review` until a later pass).
    RestartRun {
        action_id: String,
        expected_step: u64,
        new_run_id: String,
        outline: Vec<OutlineChunk>,
    },
}

impl TutorAction {
    fn action_id(&self) -> &str {
        match self {
            Self::GotIt { action_id, .. }
            | Self::GoDeeper { action_id, .. }
            | Self::ExplainDifferently { action_id, .. }
            | Self::SkipCheck { action_id, .. }
            | Self::AnswerCheck { action_id, .. }
            | Self::SkipTopic { action_id, .. }
            | Self::CompleteApplication { action_id, .. }
            | Self::RestartRun { action_id, .. } => action_id,
        }
    }

    fn expected_step(&self) -> u64 {
        match self {
            Self::GotIt { expected_step, .. }
            | Self::GoDeeper { expected_step, .. }
            | Self::ExplainDifferently { expected_step, .. }
            | Self::SkipCheck { expected_step, .. }
            | Self::AnswerCheck { expected_step, .. }
            | Self::SkipTopic { expected_step, .. }
            | Self::CompleteApplication { expected_step, .. }
            | Self::RestartRun { expected_step, .. } => *expected_step,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionError {
    /// Stale step or illegal action for current state (HTTP 409).
    Conflict(&'static str),
}

pub fn mean_latest_scores(scores: &BTreeMap<String, f64>) -> Option<f64> {
    if scores.is_empty() {
        None
    } else {
        Some(scores.values().sum::<f64>() / scores.len() as f64)
    }
}

pub fn application_gate(
    checks_served: u32,
    latest: &BTreeMap<String, f64>,
    threshold: f64,
) -> Result<f64, GateFail> {
    if checks_served == 0 {
        return Ok(f64::NAN); // sentinel: pass with no mean
    }
    let mean = mean_latest_scores(latest).unwrap_or(0.0);
    if mean >= threshold {
        Ok(mean)
    } else {
        Err(GateFail { mean })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GateFail {
    pub mean: f64,
}

pub fn transition(
    state: TutorSessionState,
    action: TutorAction,
    settings: &TutorSettings,
    clock: &dyn Clock,
) -> Result<(TutorSessionState, Vec<TutorEffect>), TransitionError> {
    transition_with_again(state, action, settings, clock, 0.4)
}

/// Same as [`transition`], with the resolved `again_below` threshold (missed check).
pub fn transition_with_again(
    mut state: TutorSessionState,
    action: TutorAction,
    settings: &TutorSettings,
    clock: &dyn Clock,
    again_below: f64,
) -> Result<(TutorSessionState, Vec<TutorEffect>), TransitionError> {
    let settings = settings
        .clone()
        .normalized()
        .map_err(|_| TransitionError::Conflict("invalid tutor settings"))?;

    if state.ended_at.is_some() {
        return Err(TransitionError::Conflict("session ended"));
    }

    let action_id = action.action_id().to_owned();
    let expected = action.expected_step();

    if state.last_action_id.as_deref() == Some(action_id.as_str()) {
        return Ok((state.clone(), state.last_effects.clone()));
    }
    if expected != state.step {
        return Err(TransitionError::Conflict("stale expected_step"));
    }

    let now = clock.now_utc();
    let (run, effects) = apply_action(state.run, action, &settings, again_below)?;
    state.run = run;
    state.step += 1;
    state.last_action_id = Some(action_id);
    state.last_effects = effects.clone();
    state.last_activity_at = now;
    Ok((state, effects))
}

fn apply_action(
    mut run: TutorRunState,
    action: TutorAction,
    settings: &TutorSettings,
    again_below: f64,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    match action {
        TutorAction::GotIt { .. } => got_it(run, settings),
        TutorAction::GoDeeper { .. } => go_deeper(run, settings),
        TutorAction::ExplainDifferently { .. } => explain_differently(run, settings),
        TutorAction::SkipCheck { .. } => skip_check_with(run, settings),
        TutorAction::AnswerCheck { score, .. } => answer_check(run, settings, score, again_below),
        TutorAction::SkipTopic { .. } => {
            run.phase = TutorPhase::TopicDone;
            run.pending_check = None;
            Ok((run, vec![TutorEffect::TopicDone]))
        }
        TutorAction::CompleteApplication { score, .. } => complete_application(run, score),
        TutorAction::RestartRun {
            new_run_id, outline, ..
        } => {
            let needs = run.needs_review;
            let mut next = TutorRunState::new(new_run_id, outline, needs);
            let effects = if next.outline.is_empty() {
                next.phase = TutorPhase::TopicDone;
                vec![TutorEffect::TopicDone]
            } else {
                vec![TutorEffect::ServeChunk {
                    outline_index: 0,
                    chunk_id: next.outline[0].id.clone(),
                    provenance: next.outline[0].provenance,
                    depth: 0,
                }]
            };
            Ok((next, effects))
        }
    }
}

fn got_it(
    mut run: TutorRunState,
    settings: &TutorSettings,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    if run.pending_check.is_some() || run.phase == TutorPhase::PendingCheck {
        return Err(TransitionError::Conflict("check pending"));
    }
    if !matches!(run.phase, TutorPhase::Teaching) {
        return Err(TransitionError::Conflict("not teaching"));
    }
    let Some(leaving_id) = run.current_chunk_id().map(str::to_owned) else {
        return Err(TransitionError::Conflict("no current chunk"));
    };
    run.reteach_counts.remove(&leaving_id);
    run.chunks_seen += 1;
    run.chunks_since_check += 1;
    run.depth_reached = 0;

    let k = settings.check_every_n_chunks;
    if run.chunks_since_check >= k {
        return serve_delayed_check(run, settings);
    }

    let next_index = run.current_outline_index + 1;
    if next_index >= run.outline.len() {
        return finish_outline(run, settings);
    }
    run.current_outline_index = next_index;
    let chunk = &run.outline[next_index];
    let effects = vec![TutorEffect::ServeChunk {
        outline_index: next_index,
        chunk_id: chunk.id.clone(),
        provenance: chunk.provenance,
        depth: 0,
    }];
    Ok((run, effects))
}

fn serve_delayed_check(
    mut run: TutorRunState,
    settings: &TutorSettings,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    let k = settings.check_every_n_chunks;
    let before = run.checks_served;
    let idx = covers_index(run.chunks_seen, k, before);
    let chunk = run
        .outline
        .get(idx)
        .ok_or(TransitionError::Conflict("covers index out of range"))?;
    let pending = PendingCheck {
        covers_chunk_id: chunk.id.clone(),
        provenance: chunk.provenance,
        is_reteach_followup: false,
        question_id: None,
    };
    run.chunks_since_check = 0;
    run.checks_served += 1;
    run.pending_check = Some(pending.clone());
    run.phase = TutorPhase::PendingCheck;
    Ok((
        run,
        vec![TutorEffect::ServeCheck {
            covers_chunk_id: pending.covers_chunk_id,
            provenance: pending.provenance,
            is_reteach_followup: false,
        }],
    ))
}

fn finish_outline(
    mut run: TutorRunState,
    settings: &TutorSettings,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    match application_gate(
        run.checks_served,
        &run.latest_score_by_chunk,
        settings.application_question_threshold,
    ) {
        Ok(mean) => {
            run.phase = TutorPhase::GatePassed;
            run.needs_review = false;
            let mean_check = if mean.is_nan() { None } else { Some(mean) };
            Ok((run, vec![TutorEffect::GatePassed { mean_check }]))
        }
        Err(GateFail { mean }) => {
            run.needs_review = true;
            run.phase = TutorPhase::GateFailed;
            Ok((
                run,
                vec![TutorEffect::GateFailed {
                    mean_check: mean,
                    needs_review: true,
                }],
            ))
        }
    }
}

fn go_deeper(
    mut run: TutorRunState,
    settings: &TutorSettings,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    if run.pending_check.is_some() {
        return Err(TransitionError::Conflict("check pending"));
    }
    if !matches!(run.phase, TutorPhase::Teaching) {
        return Err(TransitionError::Conflict("not teaching"));
    }
    if run.depth_reached >= settings.max_depth {
        return Err(TransitionError::Conflict("max depth"));
    }
    run.depth_reached += 1;
    let idx = run.current_outline_index;
    let depth = run.depth_reached;
    let chunk = run
        .outline
        .get(idx)
        .ok_or(TransitionError::Conflict("no current chunk"))?
        .clone();
    Ok((
        run,
        vec![TutorEffect::ServeChunk {
            outline_index: idx,
            chunk_id: chunk.id,
            provenance: chunk.provenance,
            depth,
        }],
    ))
}

fn explain_differently(
    mut run: TutorRunState,
    settings: &TutorSettings,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    if run.pending_check.is_some() {
        return Err(TransitionError::Conflict("check pending"));
    }
    if !matches!(run.phase, TutorPhase::Teaching) {
        return Err(TransitionError::Conflict("not teaching"));
    }
    let id = run
        .current_chunk_id()
        .ok_or(TransitionError::Conflict("no current chunk"))?
        .to_owned();
    let provenance = run.outline[run.current_outline_index].provenance;
    run.confusion_count += 1;
    let count = run.reteach_counts.entry(id.clone()).or_insert(0);
    *count += 1;
    if *count > settings.max_reteach {
        return Ok((run, vec![TutorEffect::SuggestMoveOn { chunk_id: id }]));
    }
    Ok((
        run,
        vec![TutorEffect::ReteachChunk {
            chunk_id: id,
            provenance,
        }],
    ))
}

fn skip_check_with(
    mut run: TutorRunState,
    settings: &TutorSettings,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    let pending = run
        .pending_check
        .take()
        .ok_or(TransitionError::Conflict("no pending check"))?;
    run.latest_score_by_chunk
        .insert(pending.covers_chunk_id.clone(), 0.0);
    run.last_check_score = Some(0.0);
    run.phase = TutorPhase::Teaching;

    let mut effects = vec![TutorEffect::RecordSkipScore {
        covers_chunk_id: pending.covers_chunk_id,
        score: 0.0,
    }];

    if run.chunks_seen as usize >= run.outline.len() {
        let (run2, gate_effects) = finish_outline(run, settings)?;
        effects.extend(gate_effects);
        return Ok((run2, effects));
    }
    let next_index = run.current_outline_index + 1;
    if next_index >= run.outline.len() {
        let (run2, gate_effects) = finish_outline(run, settings)?;
        effects.extend(gate_effects);
        return Ok((run2, effects));
    }
    run.current_outline_index = next_index;
    let chunk = &run.outline[next_index];
    effects.push(TutorEffect::ServeChunk {
        outline_index: next_index,
        chunk_id: chunk.id.clone(),
        provenance: chunk.provenance,
        depth: 0,
    });
    Ok((run, effects))
}

fn answer_check(
    mut run: TutorRunState,
    settings: &TutorSettings,
    score: f64,
    again_below: f64,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    let pending = run
        .pending_check
        .clone()
        .ok_or(TransitionError::Conflict("no pending check"))?;
    run.pending_check = None;
    run.latest_score_by_chunk
        .insert(pending.covers_chunk_id.clone(), score);
    run.last_check_score = Some(score);

    let mut effects = vec![TutorEffect::RecordAttempt {
        covers_chunk_id: pending.covers_chunk_id.clone(),
        score,
        provenance: inherit_question_provenance(pending.provenance),
        source: ATTEMPT_SOURCE_TUTOR.to_owned(),
        run_id: run.run_id.clone(),
        schedule_cap_good: true,
    }];

    // Missed = Again-like: score < 0.4 (default again_below).
    let missed = score < again_below;
    if missed {
        run.confusion_count += 1;
        let count = run
            .reteach_counts
            .entry(pending.covers_chunk_id.clone())
            .or_insert(0);
        *count += 1;
        if *count > settings.max_reteach {
            effects.push(TutorEffect::SuggestMoveOn {
                chunk_id: pending.covers_chunk_id.clone(),
            });
            run.phase = TutorPhase::Teaching;
            // Stay on current outline index; learner must got_it / skip_topic.
            return Ok((run, effects));
        }
        effects.push(TutorEffect::ReteachChunk {
            chunk_id: pending.covers_chunk_id.clone(),
            provenance: pending.provenance,
        });
        // Fresh check reuses covers_chunk_id. Serving it does not bump checks_served.
        // A later miss increments reteach_counts again (shared max_reteach budget).
        let follow = PendingCheck {
            covers_chunk_id: pending.covers_chunk_id.clone(),
            provenance: pending.provenance,
            is_reteach_followup: true,
            question_id: None,
        };
        run.pending_check = Some(follow.clone());
        run.phase = TutorPhase::PendingCheck;
        effects.push(TutorEffect::ServeCheck {
            covers_chunk_id: follow.covers_chunk_id,
            provenance: follow.provenance,
            is_reteach_followup: true,
        });
        return Ok((run, effects));
    }

    // Pass: clear only this chunk's reteach entry.
    run.reteach_counts.remove(&pending.covers_chunk_id);
    run.phase = TutorPhase::Teaching;

    if run.chunks_seen as usize >= run.outline.len() {
        let (run2, gate_effects) = finish_outline(run, settings)?;
        effects.extend(gate_effects);
        return Ok((run2, effects));
    }
    let next_index = run.current_outline_index + 1;
    if next_index >= run.outline.len() {
        let (run2, gate_effects) = finish_outline(run, settings)?;
        effects.extend(gate_effects);
        return Ok((run2, effects));
    }
    run.current_outline_index = next_index;
    let chunk = &run.outline[next_index];
    effects.push(TutorEffect::ServeChunk {
        outline_index: next_index,
        chunk_id: chunk.id.clone(),
        provenance: chunk.provenance,
        depth: 0,
    });
    Ok((run, effects))
}

fn complete_application(
    mut run: TutorRunState,
    score: f64,
) -> Result<(TutorRunState, Vec<TutorEffect>), TransitionError> {
    if run.phase != TutorPhase::GatePassed {
        return Err(TransitionError::Conflict("not at application"));
    }
    let chunk = run
        .outline
        .last()
        .ok_or(TransitionError::Conflict("no outline chunk"))?;
    let covers = chunk.id.clone();
    let provenance = chunk.provenance;
    run.phase = TutorPhase::TopicDone;
    run.application_question_id = None;
    let run_id = run.run_id.clone();
    Ok((
        run,
        vec![
            TutorEffect::RecordAttempt {
                covers_chunk_id: covers,
                score,
                provenance: inherit_question_provenance(provenance),
                source: ATTEMPT_SOURCE_TUTOR.to_owned(),
                run_id,
                schedule_cap_good: true,
            },
            TutorEffect::TopicDone,
        ],
    ))
}

pub fn next_cognitive_level(
    last: Option<f64>,
    again_below: f64,
    hard_below: f64,
    good_below: f64,
) -> &'static str {
    match last {
        None => "recall",
        Some(score) if score < again_below => "recall",
        Some(score) if score < hard_below => "understand",
        Some(score) if score < good_below => "apply",
        Some(_) => "analyze",
    }
}

pub fn cap_schedule_rating(rating: crate::ReviewRating) -> crate::ReviewRating {
    if rating == crate::ReviewRating::Easy {
        crate::ReviewRating::Good
    } else {
        rating
    }
}

/// Near-identical stems: same normalized text, or token Jaccard ≥ 0.9.
pub fn stems_near_duplicate(a: &str, b: &str) -> bool {
    let left = normalize_stem(a);
    let right = normalize_stem(b);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    if left == right {
        return true;
    }
    let la: std::collections::BTreeSet<&str> = left.split(' ').collect();
    let ra: std::collections::BTreeSet<&str> = right.split(' ').collect();
    let inter = la.intersection(&ra).count();
    let union = la.union(&ra).count();
    union > 0 && (inter as f64) / (union as f64) >= 0.9
}

fn normalize_stem(raw: &str) -> String {
    raw.chars()
        .flat_map(|c| {
            if c.is_alphanumeric() {
                Some(c.to_ascii_lowercase())
            } else {
                Some(' ')
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn template_mode() -> String {
    "template".into()
}

pub fn new_session(
    run_id: String,
    outline: Vec<OutlineChunk>,
    clock: &dyn Clock,
    needs_review: bool,
) -> TutorSessionState {
    let run = TutorRunState::new(run_id, outline, needs_review);
    TutorSessionState {
        step: 0,
        last_action_id: None,
        last_effects: Vec::new(),
        run,
        last_activity_at: clock.now_utc(),
        ended_at: None,
        model_mode: template_mode(),
        scope_topic_ids: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FakeClock;

    fn outline(n: usize) -> Vec<OutlineChunk> {
        (0..n)
            .map(|i| OutlineChunk {
                id: ((b'A' + i as u8) as char).to_string(),
                provenance: if i == 2 {
                    TutorProvenance::Supplemented
                } else {
                    TutorProvenance::FromSource
                },
            })
            .collect()
    }

    fn session(n: usize) -> (TutorSessionState, TutorSettings, FakeClock) {
        let clock = FakeClock::new(
            DateTime::parse_from_rfc3339("2026-06-05T12:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
        );
        let state = new_session("run-1".into(), outline(n), &clock, false);
        (state, TutorSettings::default(), clock)
    }

    #[test]
    fn covers_chunk_rotation_table() {
        // k=3
        assert_eq!(covers_index(3, 3, 0), 0); // A
        assert_eq!(covers_index(6, 3, 1), 4); // E
        assert_eq!(covers_index(9, 3, 2), 6); // G
        // k=2
        assert_eq!(covers_index(2, 2, 0), 0); // A
        assert_eq!(covers_index(4, 2, 1), 2); // C
        assert_eq!(covers_index(6, 2, 2), 4); // E
    }

    #[test]
    fn got_it_clears_only_left_chunk_reteach() {
        let (mut state, settings, clock) = session(6);
        state.run.reteach_counts.insert("A".into(), 1);
        state.run.reteach_counts.insert("B".into(), 2);
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "a1".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(!state.run.reteach_counts.contains_key("A"));
        assert_eq!(state.run.reteach_counts.get("B"), Some(&2));
    }

    #[test]
    fn reteach_cap_third_miss_stops() {
        let (state, mut settings, clock) = session(6);
        settings.max_reteach = 2;
        settings.check_every_n_chunks = 2;
        // Advance to first check: got_it on A, got_it on B → check covers A
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g1".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let (state, effects) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g2".into(),
                expected_step: 1,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(effects.iter().any(|e| matches!(e, TutorEffect::ServeCheck { .. })));

        // Miss 1
        let (state, _) = transition(
            state,
            TutorAction::AnswerCheck {
                action_id: "m1".into(),
                expected_step: 2,
                score: 0.2,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(state.run.pending_check.is_some());
        // Miss 2
        let (state, _) = transition(
            state,
            TutorAction::AnswerCheck {
                action_id: "m2".into(),
                expected_step: 3,
                score: 0.1,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(state.run.pending_check.is_some());
        // Miss 3 → stop
        let (state, effects) = transition(
            state,
            TutorAction::AnswerCheck {
                action_id: "m3".into(),
                expected_step: 4,
                score: 0.0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(effects
            .iter()
            .any(|e| matches!(e, TutorEffect::SuggestMoveOn { .. })));
        assert!(state.run.pending_check.is_none());
        assert!(state.run.reteach_counts.get("A").copied().unwrap_or(0) > 2);
        assert_eq!(state.run.checks_served, 1);
    }

    #[test]
    fn skip_check_score_zero_no_attempt_effect() {
        let (state, mut settings, clock) = session(4);
        settings.check_every_n_chunks = 2;
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g1".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g2".into(),
                expected_step: 1,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let (state, effects) = transition(
            state,
            TutorAction::SkipCheck {
                action_id: "s1".into(),
                expected_step: 2,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(effects
            .iter()
            .any(|e| matches!(e, TutorEffect::RecordSkipScore { score: 0.0, .. })));
        assert!(!effects
            .iter()
            .any(|e| matches!(e, TutorEffect::RecordAttempt { .. })));
        assert!(!effects
            .iter()
            .any(|e| matches!(e, TutorEffect::ReteachChunk { .. })));
        assert_eq!(state.run.reteach_counts.get("A"), None);
        assert_eq!(state.run.confusion_count, 0);
        assert_eq!(state.run.latest_score_by_chunk.get("A"), Some(&0.0));
    }

    #[test]
    fn gate_pass_fail_and_no_checks() {
        let settings = TutorSettings::default();
        // no checks
        assert!(application_gate(0, &BTreeMap::new(), 0.7).is_ok());
        // pass
        let mut m = BTreeMap::new();
        m.insert("A".into(), 0.8);
        m.insert("B".into(), 0.9);
        assert!(application_gate(2, &m, 0.7).is_ok());
        // fail
        m.insert("A".into(), 0.2);
        m.insert("B".into(), 0.3);
        assert!(application_gate(2, &m, 0.7).is_err());
        let _ = settings;
    }

    #[test]
    fn needs_review_cleared_only_by_later_passing_run() {
        let (state, mut settings, clock) = session(2);
        settings.check_every_n_chunks = 2;
        settings.application_question_threshold = 0.7;
        // Two got_its → check; skip with 0; then outline done → fail gate
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g1".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g2".into(),
                expected_step: 1,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let (state, effects) = transition(
            state,
            TutorAction::SkipCheck {
                action_id: "sk".into(),
                expected_step: 2,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, TutorEffect::GateFailed { .. }))
        );
        assert!(state.run.needs_review);
        assert_eq!(state.run.phase, TutorPhase::GateFailed);

        // Restart run — needs_review stays until a later pass
        let step = state.step;
        let (state, _) = transition(
            state,
            TutorAction::RestartRun {
                action_id: "r1".into(),
                expected_step: step,
                new_run_id: "run-2".into(),
                outline: outline(1),
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(state.run.needs_review);

        // Tiny outline, no checks served → gate pass clears needs_review
        let step = state.step;
        let (state, effects) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g3".into(),
                expected_step: step,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert!(effects
            .iter()
            .any(|e| matches!(e, TutorEffect::GatePassed { .. })));
        assert_eq!(state.run.phase, TutorPhase::GatePassed);
        assert!(!state.run.needs_review);
    }

    #[test]
    fn go_deeper_cap() {
        let (state, mut settings, clock) = session(3);
        settings.max_depth = 3;
        let mut state = state;
        for i in 0..3 {
            let (s, _) = transition(
                state,
                TutorAction::GoDeeper {
                    action_id: format!("d{i}"),
                    expected_step: i as u64,
                },
                &settings,
                &clock,
            )
            .unwrap();
            state = s;
        }
        let err = transition(
            state,
            TutorAction::GoDeeper {
                action_id: "d4".into(),
                expected_step: 3,
            },
            &settings,
            &clock,
        );
        assert!(matches!(err, Err(TransitionError::Conflict("max depth"))));
    }

    #[test]
    fn points_cap_partial_clip_nairobi_midnight() {
        let clock = FakeClock::new(
            DateTime::parse_from_rfc3339("2026-06-05T20:59:00Z")
                .unwrap()
                .with_timezone(&Utc),
        );
        let (start, day) = local_day_bounds(clock.now_utc(), "Africa/Nairobi");
        assert_eq!(day, NaiveDate::from_ymd_opt(2026, 6, 5).unwrap());
        assert_eq!(clip_tutor_points(20, 60, 75), 15);
        assert_eq!(clip_tutor_points(20, 75, 75), 0);
        assert_eq!(clip_tutor_points(20, 80, 75), 0);
        // After local midnight (21:00Z) → new day
        clock.advance(Duration::minutes(2));
        let (_, day2) = local_day_bounds(clock.now_utc(), "Africa/Nairobi");
        assert_eq!(day2, NaiveDate::from_ymd_opt(2026, 6, 6).unwrap());
        assert!(clock.now_utc() >= start);
    }

    #[test]
    fn supplemented_provenance_no_auto_gold() {
        assert!(!TutorProvenance::Supplemented.may_propose_gold());
        assert!(TutorProvenance::FromSource.may_propose_gold());
        assert_eq!(
            inherit_question_provenance(TutorProvenance::Supplemented),
            TutorProvenance::Supplemented
        );
    }

    #[test]
    fn idempotent_replay_and_conflict() {
        let (state, settings, clock) = session(3);
        let (state, effects1) = transition(
            state,
            TutorAction::GotIt {
                action_id: "same".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let (state2, effects2) = transition(
            state.clone(),
            TutorAction::GotIt {
                action_id: "same".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        assert_eq!(effects1, effects2);
        assert_eq!(state2.step, state.step);
        let err = transition(
            state,
            TutorAction::GotIt {
                action_id: "other".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        );
        assert!(matches!(err, Err(TransitionError::Conflict("stale expected_step"))));
    }

    #[test]
    fn got_it_with_pending_check_is_409() {
        let (state, mut settings, clock) = session(4);
        settings.check_every_n_chunks = 2;
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g1".into(),
                expected_step: 0,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let (state, _) = transition(
            state,
            TutorAction::GotIt {
                action_id: "g2".into(),
                expected_step: 1,
            },
            &settings,
            &clock,
        )
        .unwrap();
        let err = transition(
            state,
            TutorAction::GotIt {
                action_id: "g3".into(),
                expected_step: 2,
            },
            &settings,
            &clock,
        );
        assert!(matches!(err, Err(TransitionError::Conflict("check pending"))));
    }

    #[test]
    fn idle_ended_at_not_now() {
        let last = DateTime::parse_from_rfc3339("2026-06-01T15:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let ended = idle_ended_at(last, 7, "UTC");
        assert_eq!(ended, DateTime::parse_from_rfc3339("2026-06-08T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc));
        let now = DateTime::parse_from_rfc3339("2026-06-10T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(is_idle(now, last, 7, "UTC"));
        assert!(messages_prune_due(
            DateTime::parse_from_rfc3339("2026-07-10T00:00:00Z")
                .unwrap()
                .with_timezone(&Utc),
            ended,
            "UTC"
        ));
    }
}
