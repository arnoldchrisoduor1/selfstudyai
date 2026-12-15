#![allow(dead_code)]

use serde_json::Value;

#[derive(utoipa::ToSchema)]
#[schema(rename_all = "snake_case")]
pub enum SyncState {
    Synced,
    Syncing,
    Offline,
    Error,
}

#[derive(utoipa::ToSchema)]
#[schema(rename_all = "snake_case")]
pub enum SettingSource {
    System,
    User,
    Subject,
}

#[derive(utoipa::ToSchema)]
pub struct Source {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    pub kind: String,
    pub file_name: String,
    pub content_hash: String,
    pub status: String,
    pub error: Option<String>,
    pub progress: i32,
    pub needs_reembed: bool,
    pub bytes: i64,
    pub page_count: Option<i32>,
    pub author: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct LibrarySummary {
    pub storage_used: i64,
    pub storage_quota: i64,
    pub source_count: i64,
}

#[derive(utoipa::ToSchema)]
pub struct SourceUpload {
    pub subject_id: String,
    pub title: Option<String>,
    pub kind: Option<String>,
    #[schema(value_type = String, format = Binary)]
    pub file: String,
}

#[derive(utoipa::ToSchema)]
pub struct SourceListQuery {
    pub subject_id: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct Topic {
    pub id: String,
    pub source_id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub position: i32,
    pub is_core: bool,
    pub role: String,
    pub include_in_study: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct UpdateTopic {
    pub title: Option<String>,
    pub position: Option<i32>,
    pub is_core: Option<bool>,
}

#[derive(utoipa::ToSchema)]
pub struct Chunk {
    pub id: String,
    pub source_id: String,
    pub topic_id: String,
    pub position: i32,
    pub text: String,
    pub token_count: i32,
    pub page_ref: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct SearchQuery {
    pub query: String,
    pub subject_id: Option<String>,
    pub source_id: Option<String>,
    pub topic_id: Option<String>,
    pub limit: Option<i32>,
}

#[derive(utoipa::ToSchema)]
pub struct SearchHit {
    pub chunk_id: String,
    pub source_id: String,
    pub source_title: String,
    pub topic_id: String,
    pub topic_title: String,
    pub page_ref: Option<String>,
    pub text: String,
    pub score: f32,
}

#[derive(utoipa::ToSchema)]
pub struct AiProvider {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub base_url: Option<String>,
    pub has_api_key: bool,
    pub api_key_hint: Option<String>,
    pub chat_model: String,
    pub embedding_model: String,
    pub embedding_dimensions: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct NewAiProvider {
    pub name: String,
    pub kind: String,
    pub base_url: Option<String>,
    /// Write-only. The response never returns the raw key.
    #[schema(write_only)]
    pub api_key: Option<String>,
    pub chat_model: String,
    pub embedding_model: String,
    pub embedding_dimensions: i32,
}

#[derive(utoipa::ToSchema)]
pub struct UpdateAiProvider {
    pub name: Option<String>,
    pub base_url: Option<String>,
    #[schema(write_only)]
    pub api_key: Option<String>,
    pub clear_api_key: Option<bool>,
    pub chat_model: Option<String>,
    pub embedding_model: Option<String>,
    pub embedding_dimensions: Option<i32>,
}

#[derive(utoipa::ToSchema)]
pub struct ProviderTestBody {
    pub provider_id: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct ProviderTestResponse {
    pub ok: bool,
    pub message: String,
}

#[derive(utoipa::ToSchema)]
pub struct DefaultProviderBody {
    pub provider_id: String,
}

#[derive(utoipa::ToSchema)]
pub struct WebSearchProvider {
    pub id: String,
    pub name: String,
    pub endpoint: String,
    pub has_api_key: bool,
    pub api_key_hint: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct NewWebSearchProvider {
    pub name: String,
    pub endpoint: String,
    #[schema(write_only)]
    pub api_key: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct UpdateWebSearchProvider {
    pub name: Option<String>,
    pub endpoint: Option<String>,
    #[schema(write_only)]
    pub api_key: Option<String>,
    pub clear_api_key: Option<bool>,
}

#[derive(utoipa::ToSchema)]
pub struct SessionScope {
    pub source_ids: Vec<String>,
    pub topic_ids: Vec<String>,
}

#[derive(utoipa::ToSchema)]
pub struct CreateSessionBody {
    pub subject_id: String,
    pub scope: SessionScope,
    pub grounding_mode: String,
    pub burst_size: Option<u32>,
    pub mode: Option<String>,
    pub resume_session_id: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct StudySession {
    pub id: String,
    pub subject_id: String,
    #[schema(value_type = Object)]
    pub scope: Value,
    pub grounding_mode: String,
    pub burst_size: i32,
    pub mode: String,
    pub started_at: String,
    pub ended_at: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct SubjectIdQuery {
    pub subject_id: Option<String>,
}

/// Safe to show before the learner answers. No correct option and no model answer.
#[derive(utoipa::ToSchema)]
pub struct QuestionPublic {
    pub id: String,
    pub subject_id: String,
    pub source_id: Option<String>,
    pub topic_id: Option<String>,
    pub kind: String,
    pub cognitive_level: String,
    pub stem: String,
    #[schema(value_type = Object)]
    pub options: Option<Value>,
    pub grounding: String,
    #[schema(value_type = Object)]
    pub citations: Value,
    pub is_gold: bool,
    pub gold_status: String,
    pub status: String,
    pub generated_by: Option<String>,
    pub prompt_version: Option<String>,
    pub created_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct Question {
    pub id: String,
    pub subject_id: String,
    pub source_id: Option<String>,
    pub topic_id: Option<String>,
    pub kind: String,
    pub cognitive_level: String,
    pub stem: String,
    #[schema(value_type = Object)]
    pub options: Option<Value>,
    pub correct_option: Option<String>,
    pub model_answer: Option<String>,
    pub explanation: Option<String>,
    pub grounding: String,
    #[schema(value_type = Object)]
    pub citations: Value,
    pub is_gold: bool,
    pub gold_status: String,
    pub status: String,
    pub generated_by: Option<String>,
    pub prompt_version: Option<String>,
    pub created_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct UpdateQuestion {
    pub stem: Option<String>,
    #[schema(value_type = Object)]
    pub options: Option<Value>,
    pub correct_option: Option<String>,
    pub model_answer: Option<String>,
    pub explanation: Option<String>,
    pub status: Option<String>,
    pub is_gold: Option<bool>,
    pub gold_status: Option<String>,
    pub cognitive_level: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct QuestionListQuery {
    pub subject_id: Option<String>,
    pub source_id: Option<String>,
    pub topic_id: Option<String>,
    pub kind: Option<String>,
    pub cognitive_level: Option<String>,
    pub gold: Option<bool>,
    pub gold_status: Option<String>,
    pub grounding: Option<String>,
    pub status: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct BurstResponse {
    pub session: StudySession,
    pub burst_index: i32,
    pub questions: Vec<QuestionPublic>,
    pub answered_ids: Vec<String>,
    pub partial_error: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct Attempt {
    pub id: String,
    pub question_id: String,
    pub session_id: Option<String>,
    pub test_id: Option<String>,
    pub answer_text: Option<String>,
    pub selected_option: Option<String>,
    pub score: f32,
    pub verdict: String,
    #[schema(value_type = Object)]
    pub feedback: Value,
    pub graded_by: String,
    pub confidence: Option<f32>,
    pub original_score: Option<f32>,
    pub original_verdict: Option<String>,
    pub time_taken_ms: Option<i64>,
    pub created_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct AnswerResponse {
    pub attempt: Attempt,
    pub question: Question,
    pub low_confidence: bool,
}

#[derive(utoipa::ToSchema)]
pub struct SubmitAnswer {
    pub question_id: String,
    pub answer_text: Option<String>,
    pub selected_option: Option<String>,
    pub time_taken_ms: Option<i64>,
}

#[derive(utoipa::ToSchema)]
pub struct OverrideGrade {
    pub verdict: String,
    pub score: Option<f32>,
}

#[derive(utoipa::ToSchema)]
pub struct GoldDecision {
    pub confirm: bool,
}

#[derive(utoipa::ToSchema)]
pub struct GoldToggle {
    pub is_gold: bool,
}

#[derive(utoipa::ToSchema)]
pub struct CognitiveMix {
    pub recall: u8,
    pub understand: u8,
    pub apply: u8,
    pub analyze: u8,
}

#[derive(utoipa::ToSchema)]
pub struct QuestionSettings {
    pub default_burst_size: u32,
    pub cognitive_mix: CognitiveMix,
    pub default_grounding_mode: String,
}

#[derive(utoipa::ToSchema)]
pub struct CardState {
    pub id: String,
    pub question_id: String,
    pub due: String,
    pub stability: f64,
    pub difficulty: f64,
    pub state: String,
    pub reps: i32,
    pub lapses: i32,
    pub last_review: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct DueQueueItem {
    pub question_id: String,
    pub card_state: CardState,
    pub overdue_days: f64,
}

#[derive(utoipa::ToSchema)]
pub struct PointsLedgerEntry {
    pub id: String,
    pub amount: i32,
    pub reason: String,
    pub attempt_id: Option<String>,
    pub test_id: Option<String>,
    #[schema(value_type = Object)]
    pub multiplier_breakdown: Value,
    pub created_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct DailyActivity {
    pub id: String,
    pub date: String,
    pub questions_answered: i32,
    pub points_earned: i32,
    pub minutes_studied: i32,
    pub goal_met: bool,
}

#[derive(utoipa::ToSchema)]
pub struct StreakInfo {
    pub current: u32,
    pub longest: u32,
    pub timezone: String,
}

#[derive(utoipa::ToSchema)]
pub struct RatingThresholds {
    pub again_below: f64,
    pub hard_below: f64,
    pub good_below: f64,
}

#[derive(utoipa::ToSchema)]
pub struct PointsConfig {
    pub base_mcq: f64,
    pub base_written: f64,
    pub level_recall: f64,
    pub level_understand: f64,
    pub level_apply: f64,
    pub level_analyze: f64,
    pub gold_multiplier: f64,
    pub streak_bonus_per_day: f64,
    pub streak_bonus_cap: f64,
    pub test_multiplier: f64,
    pub same_day_repeat_multiplier: f64,
}

#[derive(utoipa::ToSchema)]
pub struct StreakRules {
    pub daily_goal_questions: u32,
}

#[derive(utoipa::ToSchema)]
pub struct TestDefaults {
    pub question_count: u32,
    pub time_limit_s: Option<u32>,
    pub pass_mark: f64,
    pub include_gold: bool,
    pub feedback_timing: String,
    pub navigation: String,
    pub focus_mode: bool,
    pub kind_mcq_pct: u8,
    pub kind_written_pct: u8,
}

#[derive(utoipa::ToSchema)]
pub struct LearningSettings {
    pub desired_retention: f64,
    pub daily_goal: u32,
    pub new_questions_per_day: u32,
    pub review_new_ratio: f64,
    pub timezone: String,
    pub rating_thresholds: RatingThresholds,
    pub points: PointsConfig,
    pub streak: StreakRules,
    pub test_defaults: TestDefaults,
}

#[derive(utoipa::ToSchema)]
pub struct LearningSettingsSources {
    pub desired_retention: SettingSource,
    pub daily_goal: SettingSource,
    pub new_questions_per_day: SettingSource,
    pub review_new_ratio: SettingSource,
    pub timezone: SettingSource,
    pub points: SettingSource,
    pub test_defaults: SettingSource,
}

#[derive(utoipa::ToSchema)]
pub struct ResolvedLearningSettings {
    pub settings: LearningSettings,
    pub sources: LearningSettingsSources,
}

#[derive(utoipa::ToSchema)]
pub struct LearningSettingsPatch {
    pub desired_retention: Option<f64>,
    pub daily_goal: Option<u32>,
    pub new_questions_per_day: Option<u32>,
    pub review_new_ratio: Option<f64>,
    pub timezone: Option<String>,
    pub rating_thresholds: Option<RatingThresholds>,
    pub points: Option<PointsConfig>,
    pub test_defaults: Option<TestDefaults>,
}

#[derive(utoipa::ToSchema)]
pub struct ActivityQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct LedgerQuery {
    pub limit: Option<u32>,
}

#[derive(utoipa::ToSchema)]
pub struct DailyGoalProgress {
    pub date: String,
    pub answered: u32,
    pub goal: u32,
    pub points_earned: i32,
    pub goal_met: bool,
}

#[derive(utoipa::ToSchema)]
pub struct HeatmapDay {
    pub date: String,
    pub questions_answered: i32,
    pub points_earned: i32,
    pub goal_met: bool,
}

#[derive(utoipa::ToSchema)]
pub struct TrendPoint {
    pub date: String,
    pub value: f64,
}

#[derive(utoipa::ToSchema)]
pub struct MasteryRow {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub retention_estimate: f64,
    pub recent_accuracy: f64,
    pub due_count: u32,
}

#[derive(utoipa::ToSchema)]
pub struct FinalTest {
    pub id: String,
    pub subject_id: String,
    #[schema(value_type = Object)]
    pub config: Value,
    pub status: String,
    pub started_at: Option<String>,
    pub submitted_at: Option<String>,
    pub time_limit_s: Option<i32>,
    pub score: Option<f64>,
    pub pass: Option<bool>,
    pub integrity_status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct Dashboard {
    pub total_points: i64,
    pub level: u32,
    pub level_progress: f64,
    pub streak: StreakInfo,
    pub today: DailyGoalProgress,
    pub due_today: u32,
    pub heatmap: Vec<HeatmapDay>,
    pub accuracy_trend: Vec<TrendPoint>,
    pub points_trend: Vec<TrendPoint>,
    pub mastery: Vec<MasteryRow>,
    pub weakest_topics: Vec<MasteryRow>,
    pub recent_tests: Vec<FinalTest>,
}

#[derive(utoipa::ToSchema)]
pub struct BackfillResult {
    pub card_states_created: u32,
}

#[derive(utoipa::ToSchema)]
pub struct TestKindMix {
    pub mcq_pct: u8,
    pub written_pct: u8,
}

#[derive(utoipa::ToSchema)]
pub struct TestConfig {
    pub subject_id: String,
    pub source_ids: Vec<String>,
    pub topic_ids: Vec<String>,
    pub question_count: u32,
    pub time_limit_s: Option<u32>,
    pub kinds: TestKindMix,
    pub cognitive_mix: CognitiveMix,
    pub include_gold: bool,
    pub use_existing: bool,
    pub pass_mark: f64,
    pub feedback_timing: String,
    pub navigation: String,
    pub focus_mode: bool,
}

#[derive(utoipa::ToSchema)]
pub struct TestDetail {
    pub test: FinalTest,
    pub questions: Vec<QuestionPublic>,
}

#[derive(utoipa::ToSchema)]
pub struct AnswerWithLeakGuard {
    pub attempt: Attempt,
    pub question: Question,
}

#[derive(utoipa::ToSchema)]
pub struct NewIntegrityEvent {
    pub kind: String,
    pub at: Option<String>,
    #[schema(value_type = Object)]
    pub meta: Option<Value>,
}

#[derive(utoipa::ToSchema)]
pub struct IntegrityEvent {
    pub id: String,
    pub test_id: String,
    pub kind: String,
    pub at: String,
    #[schema(value_type = Object)]
    pub meta: Value,
}

#[derive(utoipa::ToSchema)]
pub struct TestQuestionResult {
    pub question_id: String,
    pub position: i32,
    pub attempt: Option<Attempt>,
    pub question: Question,
}

#[derive(utoipa::ToSchema)]
pub struct TopicBreakdown {
    pub topic_id: Option<String>,
    pub topic_title: String,
    pub answered: u32,
    pub correct: u32,
    pub average_score: f64,
}

#[derive(utoipa::ToSchema)]
pub struct TestResults {
    pub test: FinalTest,
    pub score: f64,
    pub pass: bool,
    pub time_taken_s: Option<i64>,
    pub per_question: Vec<TestQuestionResult>,
    pub topic_breakdown: Vec<TopicBreakdown>,
    pub integrity_timeline: Vec<IntegrityEvent>,
}

#[derive(utoipa::ToSchema)]
pub struct ClockBody {
    pub iso: String,
}

#[derive(utoipa::ToSchema)]
pub struct AdvanceBody {
    pub seconds: Option<i64>,
    pub hours: Option<i64>,
    pub days: Option<i64>,
}

#[derive(utoipa::ToSchema)]
pub struct ClockNow {
    pub now: String,
}

#[derive(utoipa::ToSchema)]
pub struct UserAccount {
    pub id: String,
    pub email: String,
    pub email_verified: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct AuthSessionPublic {
    pub id: String,
    pub user_id: String,
    pub kind: String,
    pub user_agent: Option<String>,
    pub created_at: String,
    pub expires_at: String,
    pub revoked_at: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct SignUp {
    pub email: String,
    pub password: String,
}

#[derive(utoipa::ToSchema)]
pub struct SignIn {
    pub email: String,
    pub password: String,
}

#[derive(utoipa::ToSchema)]
pub struct SignInCookie {
    pub user: UserAccount,
    pub session: AuthSessionPublic,
}

#[derive(utoipa::ToSchema)]
pub struct SignInDesktop {
    pub user: UserAccount,
    pub session: AuthSessionPublic,
    /// Secret the desktop client stores. The document has no example token.
    pub bearer_token: String,
}

#[derive(utoipa::ToSchema)]
#[serde(untagged)]
pub enum SignInResponse {
    Cookie(SignInCookie),
    Desktop(SignInDesktop),
}

#[derive(utoipa::ToSchema)]
pub struct AuthMe {
    pub user: UserAccount,
    pub sessions: Vec<AuthSessionPublic>,
}

#[derive(utoipa::ToSchema)]
pub struct VerifyEmail {
    pub token: String,
}

#[derive(utoipa::ToSchema)]
pub struct PasswordResetRequest {
    pub email: String,
}

#[derive(utoipa::ToSchema)]
pub struct PasswordResetConfirm {
    pub token: String,
    pub new_password: String,
}

#[derive(utoipa::ToSchema)]
pub struct LinkLocalDataRequest {
    pub confirm: bool,
}

#[derive(utoipa::ToSchema)]
pub struct LinkLocalResult {
    pub rows_linked: u64,
}

#[derive(utoipa::ToSchema)]
pub struct SyncRecord {
    pub table: String,
    pub id: String,
    pub user_id: Option<String>,
    pub version: i64,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    #[schema(value_type = Object)]
    pub payload: Value,
}

#[derive(utoipa::ToSchema)]
pub struct SyncPullRequest {
    pub device_id: String,
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

#[derive(utoipa::ToSchema)]
pub struct SyncPullResponse {
    pub records: Vec<SyncRecord>,
    pub next_cursor: Option<String>,
    pub has_more: bool,
}

#[derive(utoipa::ToSchema)]
pub struct SyncPushRequest {
    pub device_id: String,
    pub records: Vec<SyncRecord>,
}

#[derive(utoipa::ToSchema)]
pub struct SyncPushResponse {
    pub accepted: u32,
    pub conflicts: u32,
    pub errors: Vec<String>,
}

#[derive(utoipa::ToSchema)]
pub struct SyncStatusDevice {
    pub device_id: String,
    pub last_sync_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct SyncStatus {
    pub state: SyncState,
    pub last_sync_at: Option<String>,
    pub message: Option<String>,
    pub encrypted: Option<bool>,
    pub devices: Option<Vec<SyncStatusDevice>>,
}

#[derive(utoipa::ToSchema)]
pub struct CreditsLedgerEntry {
    pub id: String,
    pub user_id: String,
    pub amount: i64,
    pub kind: String,
    pub reference: Option<String>,
    pub created_at: String,
}

#[derive(utoipa::ToSchema)]
pub struct CreditsBalance {
    pub balance: i64,
    pub reserved: i64,
    pub available: i64,
}

#[derive(utoipa::ToSchema)]
pub struct TopUpRequest {
    pub amount_credits: i64,
    pub idempotency_key: String,
}

#[derive(utoipa::ToSchema)]
#[schema(as = Job)]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub progress: i32,
    pub error: Option<String>,
    pub resource_table: Option<String>,
    pub resource_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}

#[derive(utoipa::ToSchema)]
pub struct ExportBundle {
    pub exported_at: String,
    pub user_id: Option<String>,
    pub subjects: Vec<crate::openapi::SubjectSchema>,
    pub settings: Vec<crate::openapi::SettingSchema>,
    pub profiles: Vec<crate::openapi::LocalProfileSchema>,
}
