#![allow(dead_code)]

use utoipa::OpenApi;

use crate::openapi::ApiErrorBody;
use crate::openapi_schemas::*;

#[derive(OpenApi)]
#[openapi(paths(
    library_summary,
    sources_list,
    sources_upload,
    sources_get,
    sources_delete,
    sources_reembed,
    topics_list,
    topics_update,
    chunks_list,
    search,
    providers_list,
    providers_create,
    providers_get,
    providers_update,
    providers_delete,
    providers_test,
    providers_default,
    sessions_list,
    sessions_create,
    sessions_get,
    sessions_end,
    sessions_burst,
    sessions_answer,
    sessions_override,
    questions_list,
    questions_get,
    questions_update,
    questions_delete,
    questions_archive,
    questions_flag,
    questions_gold_queue,
    questions_gold_review,
    questions_gold_toggle,
    question_settings_get,
    question_settings_update,
    web_search_list,
    web_search_create,
    web_search_get,
    web_search_update,
    web_search_delete,
    web_search_test,
    web_search_default,
    learning_settings_get,
    learning_settings_patch,
    due_queue,
    due_queue_forecast,
    due_queue_projection,
    due_queue_next_batch,
    learning_settings_reset,
    learning_settings_optimize,
    sources_imports,
    sources_url,
    sources_cancel,
    sources_retry,
    dashboard,
    points_ledger,
    streak,
    daily_activity,
    learning_backfill,
    tests_list,
    tests_create,
    tests_get,
    tests_start,
    tests_answer,
    tests_submit,
    tests_expire,
    tests_integrity,
    tests_results,
    dev_clock_set,
    dev_clock_advance,
    auth_sign_up,
    auth_sign_in,
    auth_me,
    auth_verify,
    auth_password_reset,
    auth_password_reset_confirm,
    auth_logout,
    auth_logout_all,
    auth_delete_account,
    auth_link_local,
    sync_status,
    sync_pull,
    sync_push,
    credits_balance,
    credits_ledger,
    credits_ledger_csv,
    credits_auto_reload,
    credits_topup,
    credits_admin_adjust,
    export_data,
    exports_deck,
    sessions_preview,
    cards_bury,
    learning_settings_clear_override,
    tests_upcoming,
    analytics_concepts,
    analytics_retention,
    subjects_syllabus,
    subjects_progress,
    subjects_resume,
    jobs_get,
    inference_mode_get,
    inference_mode_put,
    inference_mode_test,
    search_answer,
    sessions_recommendation,
    sessions_retake,
    tests_results_export,
    tests_cards_from_mistakes,
    analytics_window,
    analytics_study_time,
    analytics_quizzes,
    points_breakdown,
    activity_list,
    exports_analytics,
    tutor_sessions_list,
    tutor_sessions_create,
    tutor_sessions_get,
    tutor_sessions_act,
    tutor_sessions_answer,
    tutor_sessions_restart,
    tutor_sessions_chat,
    tutor_sessions_simulate_block,
))]
pub struct RemainingApi;

#[utoipa::path(get, path = "/library/summary", operation_id = "library_summary", responses((status = 200, description = "source_metadata on. Auth: optional.", body = LibrarySummary), (status = 404, description = "source_metadata is off", body = ApiErrorBody)))]
pub fn library_summary() {}

#[utoipa::path(get, path = "/sources", operation_id = "sources_list", params(("subject_id" = Option<String>, Query, description = "Filter")), responses((status = 200, description = "Auth: optional. JSON array.", body = [Source]), (status = 400, body = ApiErrorBody)))]
pub fn sources_list() {}

#[utoipa::path(post, path = "/sources", operation_id = "sources_upload", request_body(content = SourceUpload, content_type = "multipart/form-data"), responses((status = 201, description = "Auth: optional.", body = Source), (status = 400, body = ApiErrorBody)))]
pub fn sources_upload() {}

#[utoipa::path(get, path = "/sources/{id}", operation_id = "sources_get", params(("id" = String, Path, description = "Source id")), responses((status = 200, description = "Auth: none.", body = Source), (status = 404, body = ApiErrorBody)))]
pub fn sources_get() {}

#[utoipa::path(delete, path = "/sources/{id}", operation_id = "sources_delete", params(("id" = String, Path, description = "Source id")), responses((status = 204, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn sources_delete() {}

#[utoipa::path(post, path = "/sources/{id}/reembed", operation_id = "sources_reembed", params(("id" = String, Path, description = "Source id")), responses((status = 200, description = "Auth: none.", body = Source), (status = 404, body = ApiErrorBody)))]
pub fn sources_reembed() {}

#[utoipa::path(get, path = "/topics", operation_id = "topics_list", params(("source_id" = String, Query, description = "Source id")), responses((status = 200, description = "Auth: none. JSON array.", body = [Topic]), (status = 404, body = ApiErrorBody)))]
pub fn topics_list() {}

#[utoipa::path(patch, path = "/topics/{id}", operation_id = "topics_update", params(("id" = String, Path, description = "Topic id")), request_body = UpdateTopic, responses((status = 200, description = "Auth: none.", body = Topic), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn topics_update() {}

#[utoipa::path(get, path = "/chunks", operation_id = "chunks_list", params(("source_id" = String, Query, description = "Source id"), ("topic_id" = Option<String>, Query, description = "Topic id")), responses((status = 200, description = "Auth: none. JSON array.", body = [Chunk]), (status = 404, body = ApiErrorBody)))]
pub fn chunks_list() {}

#[utoipa::path(post, path = "/search", operation_id = "search", request_body = SearchQuery, responses((status = 200, description = "Auth: none. JSON array.", body = [SearchHit]), (status = 400, body = ApiErrorBody)))]
pub fn search() {}

#[utoipa::path(get, path = "/ai-providers", operation_id = "providers_list", responses((status = 200, description = "Auth: none. JSON array. No raw keys.", body = [AiProvider])))]
pub fn providers_list() {}

#[utoipa::path(post, path = "/ai-providers", operation_id = "providers_create", request_body = NewAiProvider, responses((status = 201, description = "Auth: none.", body = AiProvider), (status = 400, body = ApiErrorBody)))]
pub fn providers_create() {}

#[utoipa::path(get, path = "/ai-providers/{id}", operation_id = "providers_get", params(("id" = String, Path, description = "Provider id")), responses((status = 200, description = "Auth: none.", body = AiProvider), (status = 404, body = ApiErrorBody)))]
pub fn providers_get() {}

#[utoipa::path(patch, path = "/ai-providers/{id}", operation_id = "providers_update", params(("id" = String, Path, description = "Provider id")), request_body = UpdateAiProvider, responses((status = 200, description = "Auth: none.", body = AiProvider), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn providers_update() {}

#[utoipa::path(delete, path = "/ai-providers/{id}", operation_id = "providers_delete", params(("id" = String, Path, description = "Provider id")), responses((status = 204, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn providers_delete() {}

#[utoipa::path(post, path = "/ai-providers/test", operation_id = "providers_test", request_body = ProviderTestBody, responses((status = 200, description = "Auth: none.", body = ProviderTestResponse), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn providers_test() {}

#[utoipa::path(post, path = "/ai-providers/default", operation_id = "providers_default", request_body = DefaultProviderBody, responses((status = 204, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn providers_default() {}

#[utoipa::path(get, path = "/sessions", operation_id = "sessions_list", params(("subject_id" = String, Query, description = "Subject id")), responses((status = 200, description = "Auth: none. Open sessions. JSON array.", body = [StudySession]), (status = 400, body = ApiErrorBody)))]
pub fn sessions_list() {}

#[utoipa::path(post, path = "/sessions", operation_id = "sessions_create", request_body = CreateSessionBody, responses((status = 201, description = "Auth: none.", body = StudySession), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn sessions_create() {}

#[utoipa::path(get, path = "/sessions/{id}", operation_id = "sessions_get", params(("id" = String, Path, description = "Session id")), responses((status = 200, description = "Auth: none.", body = StudySession), (status = 404, body = ApiErrorBody)))]
pub fn sessions_get() {}

#[utoipa::path(post, path = "/sessions/{id}/end", operation_id = "sessions_end", params(("id" = String, Path, description = "Session id")), responses((status = 200, description = "Auth: none.", body = StudySession), (status = 404, body = ApiErrorBody)))]
pub fn sessions_end() {}

#[utoipa::path(get, path = "/sessions/{id}/burst", operation_id = "sessions_burst", params(("id" = String, Path, description = "Session id")), responses((status = 200, description = "Auth: optional. Questions are QuestionPublic.", body = BurstResponse), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 502, body = ApiErrorBody)))]
pub fn sessions_burst() {}

#[utoipa::path(post, path = "/sessions/{id}/answer", operation_id = "sessions_answer", params(("id" = String, Path, description = "Session id")), request_body = SubmitAnswer, responses((status = 200, description = "Auth: none.", body = AnswerResponse), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 502, body = ApiErrorBody)))]
pub fn sessions_answer() {}

#[utoipa::path(post, path = "/sessions/{session_id}/attempts/{attempt_id}/override", operation_id = "sessions_override", params(("session_id" = String, Path, description = "Session id"), ("attempt_id" = String, Path, description = "Attempt id")), request_body = OverrideGrade, responses((status = 200, description = "Auth: none.", body = Attempt), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn sessions_override() {}

#[utoipa::path(get, path = "/questions", operation_id = "questions_list", params(("subject_id" = Option<String>, Query, description = "Subject"), ("source_id" = Option<String>, Query, description = "Source"), ("topic_id" = Option<String>, Query, description = "Topic"), ("kind" = Option<String>, Query, description = "Kind"), ("cognitive_level" = Option<String>, Query, description = "Level"), ("gold" = Option<bool>, Query, description = "Gold"), ("gold_status" = Option<String>, Query, description = "Gold status"), ("grounding" = Option<String>, Query, description = "Grounding"), ("status" = Option<String>, Query, description = "Status")), responses((status = 200, description = "Auth: optional. JSON array.", body = [Question])))]
pub fn questions_list() {}

#[utoipa::path(get, path = "/questions/{id}", operation_id = "questions_get", params(("id" = String, Path, description = "Question id")), responses((status = 200, description = "Auth: none.", body = Question), (status = 404, body = ApiErrorBody)))]
pub fn questions_get() {}

#[utoipa::path(patch, path = "/questions/{id}", operation_id = "questions_update", params(("id" = String, Path, description = "Question id")), request_body = UpdateQuestion, responses((status = 200, description = "Auth: none.", body = Question), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn questions_update() {}

#[utoipa::path(delete, path = "/questions/{id}", operation_id = "questions_delete", params(("id" = String, Path, description = "Question id")), responses((status = 204, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn questions_delete() {}

#[utoipa::path(post, path = "/questions/{id}/archive", operation_id = "questions_archive", params(("id" = String, Path, description = "Question id")), responses((status = 200, description = "Auth: none.", body = Question), (status = 404, body = ApiErrorBody)))]
pub fn questions_archive() {}

#[utoipa::path(post, path = "/questions/{id}/flag", operation_id = "questions_flag", params(("id" = String, Path, description = "Question id")), responses((status = 200, description = "Auth: none.", body = Question), (status = 404, body = ApiErrorBody)))]
pub fn questions_flag() {}

#[utoipa::path(get, path = "/questions/gold/queue", operation_id = "questions_gold_queue", params(("subject_id" = Option<String>, Query, description = "Subject id")), responses((status = 200, description = "Auth: none. JSON array.", body = [Question])))]
pub fn questions_gold_queue() {}

#[utoipa::path(post, path = "/questions/{id}/gold-review", operation_id = "questions_gold_review", params(("id" = String, Path, description = "Question id")), request_body = GoldDecision, responses((status = 200, description = "Auth: none.", body = Question), (status = 404, body = ApiErrorBody)))]
pub fn questions_gold_review() {}

#[utoipa::path(post, path = "/questions/{id}/gold", operation_id = "questions_gold_toggle", params(("id" = String, Path, description = "Question id")), request_body = GoldToggle, responses((status = 200, description = "Auth: none.", body = Question), (status = 404, body = ApiErrorBody)))]
pub fn questions_gold_toggle() {}

#[utoipa::path(get, path = "/question-settings", operation_id = "question_settings_get", responses((status = 200, description = "Auth: none.", body = QuestionSettings)))]
pub fn question_settings_get() {}

#[utoipa::path(patch, path = "/question-settings", operation_id = "question_settings_update", request_body = QuestionSettings, responses((status = 200, description = "Auth: none.", body = QuestionSettings), (status = 400, body = ApiErrorBody)))]
pub fn question_settings_update() {}

#[utoipa::path(get, path = "/web-search-providers", operation_id = "web_search_list", responses((status = 200, description = "Auth: none. JSON array. No raw keys.", body = [WebSearchProvider])))]
pub fn web_search_list() {}

#[utoipa::path(post, path = "/web-search-providers", operation_id = "web_search_create", request_body = NewWebSearchProvider, responses((status = 201, description = "Auth: none.", body = WebSearchProvider), (status = 400, body = ApiErrorBody)))]
pub fn web_search_create() {}

#[utoipa::path(get, path = "/web-search-providers/{id}", operation_id = "web_search_get", params(("id" = String, Path, description = "Provider id")), responses((status = 200, description = "Auth: none.", body = WebSearchProvider), (status = 404, body = ApiErrorBody)))]
pub fn web_search_get() {}

#[utoipa::path(patch, path = "/web-search-providers/{id}", operation_id = "web_search_update", params(("id" = String, Path, description = "Provider id")), request_body = UpdateWebSearchProvider, responses((status = 200, description = "Auth: none.", body = WebSearchProvider), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn web_search_update() {}

#[utoipa::path(delete, path = "/web-search-providers/{id}", operation_id = "web_search_delete", params(("id" = String, Path, description = "Provider id")), responses((status = 204, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn web_search_delete() {}

#[utoipa::path(post, path = "/web-search-providers/test", operation_id = "web_search_test", request_body = ProviderTestBody, responses((status = 200, description = "Auth: none.", body = ProviderTestResponse), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 502, body = ApiErrorBody)))]
pub fn web_search_test() {}

#[utoipa::path(post, path = "/web-search-providers/default", operation_id = "web_search_default", request_body = DefaultProviderBody, responses((status = 204, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn web_search_default() {}

#[utoipa::path(get, path = "/learning-settings", operation_id = "learning_settings_get", params(("subject_id" = Option<String>, Query, description = "Subject override")), responses((status = 200, description = "Auth: none.", body = ResolvedLearningSettings)))]
pub fn learning_settings_get() {}

#[utoipa::path(patch, path = "/learning-settings", operation_id = "learning_settings_patch", params(("subject_id" = Option<String>, Query, description = "Subject override")), request_body = LearningSettingsPatch, responses((status = 200, description = "Auth: none.", body = ResolvedLearningSettings), (status = 400, body = ApiErrorBody)))]
pub fn learning_settings_patch() {}

#[utoipa::path(get, path = "/due-queue", operation_id = "due_queue", params(("subject_id" = Option<String>, Query, description = "Subject id")), responses((status = 200, description = "Auth: none. JSON array.", body = [DueQueueItem])))]
pub fn due_queue() {}

#[utoipa::path(get, path = "/due-queue/forecast", operation_id = "due_queue_forecast", params(("days" = Option<i64>, Query, description = "1..=7")), responses((status = 200, description = "Auth: none."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn due_queue_forecast() {}

#[utoipa::path(get, path = "/due-queue/projection", operation_id = "due_queue_projection", params(("desired_retention" = f64, Query, description = "0.7..=0.99")), responses((status = 200, description = "Auth: none."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn due_queue_projection() {}

#[utoipa::path(get, path = "/due-queue/next-batch", operation_id = "due_queue_next_batch", responses((status = 200, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn due_queue_next_batch() {}

#[utoipa::path(post, path = "/learning-settings/reset-fsrs", operation_id = "learning_settings_reset", responses((status = 200, description = "Auth: none."), (status = 404, body = ApiErrorBody)))]
pub fn learning_settings_reset() {}

#[utoipa::path(post, path = "/learning-settings/optimize", operation_id = "learning_settings_optimize", responses((status = 202, description = "Auth: none."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn learning_settings_optimize() {}

#[utoipa::path(get, path = "/sources/imports", operation_id = "sources_imports", params(("limit" = Option<i64>, Query, description = "Page size"), ("offset" = Option<i64>, Query, description = "Page offset")), responses((status = 200, description = "Auth: none. Page envelope."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn sources_imports() {}

#[utoipa::path(post, path = "/sources/url", operation_id = "sources_url", responses((status = 201, description = "Auth: none.", body = Source), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 409, body = ApiErrorBody), (status = 502, body = ApiErrorBody)))]
pub fn sources_url() {}

#[utoipa::path(post, path = "/sources/{id}/cancel", operation_id = "sources_cancel", params(("id" = String, Path, description = "Source id")), responses((status = 200, description = "Auth: none."), (status = 404, body = ApiErrorBody), (status = 409, body = ApiErrorBody)))]
pub fn sources_cancel() {}

#[utoipa::path(post, path = "/sources/{id}/retry", operation_id = "sources_retry", params(("id" = String, Path, description = "Source id")), responses((status = 200, description = "Auth: none.", body = Source), (status = 404, body = ApiErrorBody), (status = 409, body = ApiErrorBody)))]
pub fn sources_retry() {}

#[utoipa::path(get, path = "/dashboard", operation_id = "dashboard", responses((status = 200, description = "Auth: none.", body = Dashboard)))]
pub fn dashboard() {}

#[utoipa::path(get, path = "/points-ledger", operation_id = "points_ledger", params(("limit" = Option<u32>, Query, description = "Max rows")), responses((status = 200, description = "Auth: none. JSON array.", body = [PointsLedgerEntry])))]
pub fn points_ledger() {}

#[utoipa::path(get, path = "/streak", operation_id = "streak", responses((status = 200, description = "Auth: none.", body = StreakInfo)))]
pub fn streak() {}

#[utoipa::path(get, path = "/daily-activity", operation_id = "daily_activity", params(("from" = Option<String>, Query, description = "Start date"), ("to" = Option<String>, Query, description = "End date")), responses((status = 200, description = "Auth: none. JSON array.", body = [DailyActivity])))]
pub fn daily_activity() {}

#[utoipa::path(post, path = "/learning/backfill", operation_id = "learning_backfill", responses((status = 200, description = "Auth: none.", body = BackfillResult), (status = 500, body = ApiErrorBody)))]
pub fn learning_backfill() {}

#[utoipa::path(get, path = "/tests", operation_id = "tests_list", params(("subject_id" = Option<String>, Query, description = "Subject id")), responses((status = 200, description = "Auth: none. JSON array.", body = [FinalTest])))]
pub fn tests_list() {}

#[utoipa::path(post, path = "/tests", operation_id = "tests_create", request_body = TestConfig, responses((status = 201, description = "Auth: none.", body = FinalTest), (status = 400, body = ApiErrorBody)))]
pub fn tests_create() {}

#[utoipa::path(get, path = "/tests/{id}", operation_id = "tests_get", params(("id" = String, Path, description = "Test id")), responses((status = 200, description = "Auth: none. In-progress questions omit answers.", body = TestDetail), (status = 404, body = ApiErrorBody)))]
pub fn tests_get() {}

#[utoipa::path(post, path = "/tests/{id}/start", operation_id = "tests_start", params(("id" = String, Path, description = "Test id")), responses((status = 200, description = "Auth: none.", body = FinalTest), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn tests_start() {}

#[utoipa::path(post, path = "/tests/{id}/answer", operation_id = "tests_answer", params(("id" = String, Path, description = "Test id")), request_body = SubmitAnswer, responses((status = 200, description = "Auth: none.", body = AnswerWithLeakGuard), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 502, body = ApiErrorBody)))]
pub fn tests_answer() {}

#[utoipa::path(post, path = "/tests/{id}/submit", operation_id = "tests_submit", params(("id" = String, Path, description = "Test id")), responses((status = 200, description = "Auth: none.", body = FinalTest), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn tests_submit() {}

#[utoipa::path(post, path = "/tests/{id}/expire", operation_id = "tests_expire", params(("id" = String, Path, description = "Test id")), responses((status = 200, description = "Auth: none.", body = FinalTest), (status = 404, body = ApiErrorBody)))]
pub fn tests_expire() {}

#[utoipa::path(post, path = "/tests/{id}/integrity-events", operation_id = "tests_integrity", params(("id" = String, Path, description = "Test id")), request_body = NewIntegrityEvent, responses((status = 201, description = "Auth: none.", body = IntegrityEvent), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn tests_integrity() {}

#[utoipa::path(get, path = "/tests/{id}/results", operation_id = "tests_results", params(("id" = String, Path, description = "Test id")), responses((status = 200, description = "Auth: none.", body = TestResults), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn tests_results() {}

#[utoipa::path(post, path = "/dev/clock", operation_id = "dev_clock_set", request_body = ClockBody, responses((status = 200, description = "Non-production. Refused when APP_ENV=production.", body = ClockNow), (status = 400, body = ApiErrorBody)))]
pub fn dev_clock_set() {}

#[utoipa::path(post, path = "/dev/clock/advance", operation_id = "dev_clock_advance", request_body = AdvanceBody, responses((status = 200, description = "Non-production. Refused when APP_ENV=production.", body = ClockNow), (status = 400, body = ApiErrorBody)))]
pub fn dev_clock_advance() {}

#[utoipa::path(post, path = "/auth/sign-up", operation_id = "auth_sign_up", request_body = SignUp, responses((status = 200, description = "Auth: none.", body = UserAccount), (status = 400, body = ApiErrorBody)))]
pub fn auth_sign_up() {}

#[utoipa::path(post, path = "/auth/sign-in", operation_id = "auth_sign_in", params(("x-study-client" = Option<String>, Header, description = "desktop returns bearer_token. Other values use a session cookie.")), request_body = SignIn, responses((status = 200, description = "Auth: none. Cookie JSON or desktop bearer JSON.", body = SignInResponse), (status = 400, body = ApiErrorBody)))]
pub fn auth_sign_in() {}

#[utoipa::path(get, path = "/auth/me", operation_id = "auth_me", responses((status = 200, description = "Auth: required. Local-only caller is 401.", body = AuthMe), (status = 401, body = ApiErrorBody)))]
pub fn auth_me() {}

#[utoipa::path(post, path = "/auth/verify", operation_id = "auth_verify", request_body = VerifyEmail, responses((status = 204, description = "Auth: none."), (status = 400, body = ApiErrorBody)))]
pub fn auth_verify() {}

#[utoipa::path(post, path = "/auth/password-reset", operation_id = "auth_password_reset", request_body = PasswordResetRequest, responses((status = 204, description = "Auth: none. Unknown email still returns 204."), (status = 400, body = ApiErrorBody)))]
pub fn auth_password_reset() {}

#[utoipa::path(post, path = "/auth/password-reset/confirm", operation_id = "auth_password_reset_confirm", request_body = PasswordResetConfirm, responses((status = 204, description = "Auth: none."), (status = 400, body = ApiErrorBody)))]
pub fn auth_password_reset_confirm() {}

#[utoipa::path(post, path = "/auth/logout", operation_id = "auth_logout", responses((status = 204, description = "Auth: required."), (status = 401, body = ApiErrorBody)))]
pub fn auth_logout() {}

#[utoipa::path(post, path = "/auth/logout-all", operation_id = "auth_logout_all", responses((status = 204, description = "Auth: required."), (status = 401, body = ApiErrorBody)))]
pub fn auth_logout_all() {}

#[utoipa::path(post, path = "/auth/delete-account", operation_id = "auth_delete_account", responses((status = 204, description = "Auth: required."), (status = 401, body = ApiErrorBody)))]
pub fn auth_delete_account() {}

#[utoipa::path(post, path = "/auth/link-local", operation_id = "auth_link_local", request_body = LinkLocalDataRequest, responses((status = 200, description = "Auth: required.", body = LinkLocalResult), (status = 400, body = ApiErrorBody), (status = 401, body = ApiErrorBody)))]
pub fn auth_link_local() {}

#[utoipa::path(get, path = "/sync/status", operation_id = "sync_status", responses((status = 200, description = "Auth: optional. Never 401.", body = SyncStatus)))]
pub fn sync_status() {}

#[utoipa::path(post, path = "/sync/pull", operation_id = "sync_pull", request_body = SyncPullRequest, responses((status = 200, description = "Auth: required.", body = SyncPullResponse), (status = 401, body = ApiErrorBody)))]
pub fn sync_pull() {}

#[utoipa::path(post, path = "/sync/push", operation_id = "sync_push", request_body = SyncPushRequest, responses((status = 200, description = "Auth: required.", body = SyncPushResponse), (status = 400, body = ApiErrorBody), (status = 401, body = ApiErrorBody)))]
pub fn sync_push() {}

#[utoipa::path(get, path = "/credits/balance", operation_id = "credits_balance", responses((status = 200, description = "Auth: required.", body = CreditsBalance), (status = 401, body = ApiErrorBody)))]
pub fn credits_balance() {}

#[utoipa::path(get, path = "/credits/ledger", operation_id = "credits_ledger", responses((status = 200, description = "Auth: required. JSON array.", body = [CreditsLedgerEntry]), (status = 401, body = ApiErrorBody)))]
pub fn credits_ledger() {}

#[utoipa::path(get, path = "/credits/ledger.csv", operation_id = "credits_ledger_csv", responses((status = 200, description = "Auth: required. Flag credits_plan. Cap 5000 rows.", content_type = "text/csv"), (status = 401, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn credits_ledger_csv() {}

#[utoipa::path(put, path = "/credits/auto-reload", operation_id = "credits_auto_reload", responses((status = 200, description = "Auth: required. Flag credits_plan.", body = CreditsBalance), (status = 400, body = ApiErrorBody), (status = 401, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn credits_auto_reload() {}

#[utoipa::path(post, path = "/credits/topup", operation_id = "credits_topup", request_body = TopUpRequest, responses((status = 200, description = "Auth: required. Idempotency is the body field idempotency_key.", body = CreditsLedgerEntry), (status = 400, body = ApiErrorBody), (status = 401, body = ApiErrorBody)))]
pub fn credits_topup() {}

#[utoipa::path(post, path = "/credits/admin/adjust", operation_id = "credits_admin_adjust", request_body = TopUpRequest, responses((status = 200, description = "Auth: required. ADMIN_USER_ID only.", body = CreditsLedgerEntry), (status = 400, body = ApiErrorBody), (status = 401, body = ApiErrorBody)))]
pub fn credits_admin_adjust() {}

#[utoipa::path(get, path = "/export", operation_id = "export_data", responses((status = 200, description = "Auth: optional. Subjects, settings, and profiles.", body = ExportBundle), (status = 400, body = ApiErrorBody)))]
pub fn export_data() {}

#[utoipa::path(get, path = "/exports/deck", operation_id = "exports_deck", params(("subject_id" = Option<String>, Query, description = "Limit to one subject")), responses((status = 200, description = "Auth: optional. JSON attachment deck.json."), (status = 404, body = ApiErrorBody)))]
pub fn exports_deck() {}

#[utoipa::path(post, path = "/sessions/{id}/preview", operation_id = "sessions_preview", params(("id" = String, Path, description = "Session id")), responses((status = 200, description = "Auth: optional. Four interval previews."), (status = 404, body = ApiErrorBody)))]
pub fn sessions_preview() {}

#[utoipa::path(post, path = "/cards/{question_id}/bury", operation_id = "cards_bury", params(("question_id" = String, Path, description = "Question id")), responses((status = 200, description = "Auth: optional."), (status = 404, body = ApiErrorBody)))]
pub fn cards_bury() {}

#[utoipa::path(delete, path = "/learning-settings/overrides", operation_id = "learning_settings_clear_override", params(("subject_id" = String, Query, description = "Subject id")), responses((status = 200, description = "Auth: optional. Resolved settings."), (status = 404, body = ApiErrorBody)))]
pub fn learning_settings_clear_override() {}

#[utoipa::path(get, path = "/tests/upcoming", operation_id = "tests_upcoming", params(("subject_id" = Option<String>, Query, description = "Subject id")), responses((status = 200, description = "Auth: optional."), (status = 404, body = ApiErrorBody)))]
pub fn tests_upcoming() {}

#[utoipa::path(get, path = "/analytics/concepts", operation_id = "analytics_concepts", params(("subject_id" = Option<String>, Query, description = "Subject id")), responses((status = 200, description = "Auth: optional."), (status = 404, body = ApiErrorBody)))]
pub fn analytics_concepts() {}

#[utoipa::path(get, path = "/analytics/retention", operation_id = "analytics_retention", responses((status = 200, description = "Auth: optional."), (status = 404, body = ApiErrorBody)))]
pub fn analytics_retention() {}

#[utoipa::path(get, path = "/subjects/{id}/syllabus", operation_id = "subjects_syllabus", params(("id" = String, Path, description = "Subject id"), ("lapses" = Option<bool>, Query, description = "Keep modules with lapses")), responses((status = 200, description = "Auth: optional."), (status = 404, body = ApiErrorBody)))]
pub fn subjects_syllabus() {}

#[utoipa::path(get, path = "/subjects/{id}/progress", operation_id = "subjects_progress", params(("id" = String, Path, description = "Subject id")), responses((status = 200, description = "Auth: optional."), (status = 404, body = ApiErrorBody)))]
pub fn subjects_progress() {}

#[utoipa::path(get, path = "/subjects/{id}/resume", operation_id = "subjects_resume", params(("id" = String, Path, description = "Subject id")), responses((status = 200, description = "Auth: optional."), (status = 404, body = ApiErrorBody)))]
pub fn subjects_resume() {}

#[utoipa::path(get, path = "/jobs/{id}", operation_id = "jobs_get", params(("id" = String, Path, description = "Job id")), responses((status = 200, description = "Auth: optional. Flag off is 404.", body = crate::openapi_schemas::Job), (status = 404, body = ApiErrorBody)))]
pub fn jobs_get() {}

#[utoipa::path(get, path = "/inference-mode", operation_id = "inference_mode_get", responses((status = 200, description = "Auth: optional. Flag inference_mode."), (status = 404, body = ApiErrorBody)))]
pub fn inference_mode_get() {}

#[utoipa::path(put, path = "/inference-mode", operation_id = "inference_mode_put", responses((status = 200, description = "Auth: optional; cloud needs session."), (status = 400, body = ApiErrorBody), (status = 401, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn inference_mode_put() {}

#[utoipa::path(post, path = "/inference-mode/test", operation_id = "inference_mode_test", responses((status = 200, description = "Cloud ping. Auth: required for cloud."), (status = 401, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 502, body = ApiErrorBody)))]
pub fn inference_mode_test() {}

#[utoipa::path(post, path = "/search/answer", operation_id = "search_answer", responses((status = 200, description = "Cited answer. Flag cited_answers."), (status = 400, body = ApiErrorBody), (status = 401, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 502, body = ApiErrorBody)))]
pub fn search_answer() {}

#[utoipa::path(get, path = "/sessions/recommendation", operation_id = "sessions_recommendation", params(("subject_id" = String, Query, description = "Subject id")), responses((status = 200, description = "Flag quiz_sessions."), (status = 404, body = ApiErrorBody)))]
pub fn sessions_recommendation() {}

#[utoipa::path(post, path = "/sessions/{id}/retake", operation_id = "sessions_retake", params(("id" = String, Path, description = "Session id")), responses((status = 201, description = "Flag quiz_sessions."), (status = 404, body = ApiErrorBody)))]
pub fn sessions_retake() {}

#[utoipa::path(get, path = "/tests/{id}/results.export", operation_id = "tests_results_export", params(("id" = String, Path, description = "Test id")), responses((status = 200, description = "JSON attachment. Flag exam_transcript."), (status = 404, body = ApiErrorBody)))]
pub fn tests_results_export() {}

#[utoipa::path(post, path = "/tests/{id}/cards-from-mistakes", operation_id = "tests_cards_from_mistakes", params(("id" = String, Path, description = "Test id")), responses((status = 201, description = "Flag exam_transcript."), (status = 404, body = ApiErrorBody)))]
pub fn tests_cards_from_mistakes() {}

#[utoipa::path(get, path = "/analytics/window", operation_id = "analytics_window", responses((status = 200, description = "Flag reporting_window."), (status = 404, body = ApiErrorBody)))]
pub fn analytics_window() {}

#[utoipa::path(get, path = "/analytics/study-time", operation_id = "analytics_study_time", params(("from" = Option<String>, Query, description = "Start date"), ("to" = Option<String>, Query, description = "End date")), responses((status = 200, description = "Flag study_time."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn analytics_study_time() {}

#[utoipa::path(get, path = "/analytics/quizzes", operation_id = "analytics_quizzes", responses((status = 200, description = "Quiz attempt read: hard cards cleared, subject movement, comebacks.")))]
pub fn analytics_quizzes() {}

#[utoipa::path(get, path = "/points/breakdown", operation_id = "points_breakdown", params(("from" = Option<String>, Query, description = "Start date"), ("to" = Option<String>, Query, description = "End date")), responses((status = 200, description = "Flag points_breakdown."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn points_breakdown() {}

#[utoipa::path(get, path = "/activity", operation_id = "activity_list", params(("limit" = Option<i64>, Query, description = "Page size"), ("offset" = Option<i64>, Query, description = "Offset")), responses((status = 200, description = "Flag activity_feed. T-001 page."), (status = 404, body = ApiErrorBody)))]
pub fn activity_list() {}

#[utoipa::path(get, path = "/exports/analytics", operation_id = "exports_analytics", params(("from" = Option<String>, Query, description = "Start date"), ("to" = Option<String>, Query, description = "End date")), responses((status = 200, description = "Flag analytics_export. JSON attachment."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn exports_analytics() {}

#[utoipa::path(get, path = "/tutor/sessions", operation_id = "tutor_sessions_list", responses((status = 200, description = "Flag tutor_mode. Auth: optional. Runs idle auto-end and message prune."), (status = 404, body = ApiErrorBody)))]
pub fn tutor_sessions_list() {}

#[utoipa::path(post, path = "/tutor/sessions", operation_id = "tutor_sessions_create", responses((status = 200, description = "Flag tutor_mode. Start or fill a weak topic."), (status = 400, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn tutor_sessions_create() {}

#[utoipa::path(get, path = "/tutor/sessions/{id}", operation_id = "tutor_sessions_get", params(("id" = String, Path, description = "Tutor session id")), responses((status = 200, description = "Flag tutor_mode. Session, messages, chunk, and check."), (status = 404, body = ApiErrorBody)))]
pub fn tutor_sessions_get() {}

#[utoipa::path(post, path = "/tutor/sessions/{id}/act", operation_id = "tutor_sessions_act", params(("id" = String, Path, description = "Tutor session id")), responses((status = 200, description = "Flag tutor_mode. got_it, go_deeper, explain_differently, skip_topic, skip_check."), (status = 402, body = ApiErrorBody), (status = 404, body = ApiErrorBody), (status = 409, body = ApiErrorBody)))]
pub fn tutor_sessions_act() {}

#[utoipa::path(post, path = "/tutor/sessions/{id}/answer", operation_id = "tutor_sessions_answer", params(("id" = String, Path, description = "Tutor session id")), responses((status = 200, description = "Flag tutor_mode. Grade a check or application question."), (status = 404, body = ApiErrorBody), (status = 409, body = ApiErrorBody)))]
pub fn tutor_sessions_answer() {}

#[utoipa::path(post, path = "/tutor/sessions/{id}/restart", operation_id = "tutor_sessions_restart", params(("id" = String, Path, description = "Tutor session id")), responses((status = 200, description = "Flag tutor_mode. New run. needs_review stays until a later gate passes."), (status = 404, body = ApiErrorBody), (status = 409, body = ApiErrorBody)))]
pub fn tutor_sessions_restart() {}

#[utoipa::path(post, path = "/tutor/sessions/{id}/chat", operation_id = "tutor_sessions_chat", params(("id" = String, Path, description = "Tutor session id")), responses((status = 200, description = "Flag tutor_mode. text/event-stream. Chat does not change counters."), (status = 402, body = ApiErrorBody), (status = 404, body = ApiErrorBody)))]
pub fn tutor_sessions_chat() {}

#[utoipa::path(post, path = "/tutor/sessions/{id}/simulate-block", operation_id = "tutor_sessions_simulate_block", params(("id" = String, Path, description = "Tutor session id")), responses((status = 200, description = "Non-production. Sets credit_blocked."), (status = 404, body = ApiErrorBody)))]
pub fn tutor_sessions_simulate_block() {}
