pub mod health;
pub mod openapi;
mod auth;
mod chunks;
pub mod credits;
mod dev_clock;
mod export;
pub mod flags;
mod jobs;
mod sync;
mod learning;
mod phase3;
mod phase4;
mod phase5_handlers;
pub mod profiles;
mod providers;
mod question_settings;
mod questions;
mod search;
mod sessions;
pub mod settings;
mod sources;
pub mod subjects;
mod tests;
mod topics;
mod tutor;
mod web_search;

use axum::routing::{get, post};
use axum::Router;

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/healthz", get(health::health))
        .route("/openapi.json", get(openapi::document))
        .route("/flags", get(flags::list))
        .route("/jobs/{id}", get(jobs::get_one))
        .route("/subjects", get(subjects::list).post(subjects::create))
        .route("/subjects/{id}/syllabus", get(phase3::syllabus))
        .route("/subjects/{id}/progress", get(phase3::progress))
        .route("/subjects/{id}/resume", get(phase3::resume))
        .route(
            "/subjects/{id}",
            get(subjects::get_one)
                .patch(subjects::update)
                .delete(subjects::delete_one),
        )
        .route("/settings", get(settings::list).post(settings::create))
        .route(
            "/settings/{id}",
            get(settings::get_one)
                .patch(settings::update)
                .delete(settings::delete_one),
        )
        .route(
            "/local-profiles",
            get(profiles::list).post(profiles::create),
        )
        .route(
            "/local-profiles/{id}",
            get(profiles::get_one)
                .patch(profiles::update)
                .delete(profiles::delete_one),
        )
        .route("/library/summary", get(sources::summary))
        .route("/sources/imports", get(sources::imports))
        .route("/sources/url", post(sources::import_url))
        .route("/sources", get(sources::list).post(sources::upload))
        .route(
            "/sources/{id}",
            get(sources::get_one).delete(sources::delete_one),
        )
        .route("/sources/{id}/cancel", post(sources::cancel))
        .route("/sources/{id}/retry", post(sources::retry))
        .route("/sources/{id}/reembed", post(sources::reembed))
        .route(
            "/sources/{id}/pages/{page}",
            get(crate::source_pages::get_page),
        )
        .route("/chunks/{id}/anchor", get(chunks::anchor))
        .route("/topics", get(topics::list))
        .route("/topics/{id}", axum::routing::patch(topics::update))
        .route("/chunks", get(topics::list_chunks))
        .route("/search", post(search::search))
        .route("/search/answer", post(phase4::search_answer))
        .route(
            "/inference-mode",
            get(phase4::get_inference_mode).put(phase4::put_inference_mode),
        )
        .route("/inference-mode/test", post(phase4::test_inference_mode))
        .route(
            "/ai-providers",
            get(providers::list).post(providers::create),
        )
        .route(
            "/ai-providers/{id}",
            get(providers::get_one)
                .patch(providers::update)
                .delete(providers::delete_one),
        )
        .route("/ai-providers/test", post(providers::test_connection))
        .route("/ai-providers/default", post(providers::set_default))
        .route("/sessions", get(sessions::list_open).post(sessions::create))
        .route("/sessions/recommendation", get(phase4::recommendation))
        .route("/sessions/{id}", get(sessions::get_one))
        .route("/sessions/{id}/end", post(sessions::end))
        .route("/sessions/{id}/burst", get(sessions::next_burst))
        .route("/sessions/{id}/preview", post(phase3::preview))
        .route("/sessions/{id}/answer", post(sessions::answer))
        .route("/sessions/{id}/retake", post(phase4::retake))
        .route(
            "/sessions/{session_id}/attempts/{attempt_id}/override",
            post(sessions::override_grade),
        )
        .route("/questions/gold/queue", get(questions::gold_queue))
        .route("/questions", get(questions::list))
        .route("/questions/{id}/archive", post(questions::archive))
        .route("/questions/{id}/flag", post(questions::flag))
        .route("/questions/{id}/gold-review", post(questions::gold_review))
        .route("/questions/{id}/gold", post(questions::gold_toggle))
        .route(
            "/questions/{id}",
            get(questions::get_one)
                .patch(questions::update)
                .delete(questions::delete_one),
        )
        .route(
            "/question-settings",
            get(question_settings::get).patch(question_settings::update),
        )
        .route(
            "/web-search-providers",
            get(web_search::list).post(web_search::create),
        )
        .route("/web-search-providers/test", post(web_search::test_connection))
        .route("/web-search-providers/default", post(web_search::set_default))
        .route(
            "/web-search-providers/{id}",
            get(web_search::get_one)
                .patch(web_search::update)
                .delete(web_search::delete_one),
        )
        .route(
            "/learning-settings",
            get(learning::get_settings).patch(learning::patch_settings),
        )
        .route("/learning-settings/reset-fsrs", post(learning::reset_fsrs))
        .route("/learning-settings/overrides", axum::routing::delete(phase3::clear_override))
        .route("/learning-settings/optimize", post(learning::optimize))
        .route("/due-queue/forecast", get(learning::forecast))
        .route("/due-queue/projection", get(learning::projection))
        .route("/due-queue/next-batch", get(learning::next_batch))
        .route("/due-queue", get(learning::get_due_queue))
        .route("/dashboard", get(learning::dashboard))
        .route("/points-ledger", get(learning::ledger))
        .route("/streak", get(learning::streak))
        .route("/daily-activity", get(learning::daily_activity))
        .route("/learning/backfill", post(learning::run_backfill))
        .route("/cards/{question_id}/bury", post(phase3::bury))
        .route("/tests/upcoming", get(phase3::upcoming))
        .route("/analytics/concepts", get(phase3::concepts))
        .route("/analytics/retention", get(phase3::retention))
        .route(
            "/analytics/window",
            get(phase5_handlers::analytics_window),
        )
        .route("/analytics/study-time", get(phase5_handlers::study_time))
        .route("/analytics/quizzes", get(phase5_handlers::quiz_insights))
        .route("/points/breakdown", get(phase5_handlers::points_breakdown))
        .route("/activity", get(phase5_handlers::activity))
        .route("/exports/analytics", get(phase5_handlers::analytics_export))
        .route("/tests", get(tests::list).post(tests::create))
        .route("/tests/{id}", get(tests::get_one))
        .route("/tests/{id}/start", post(tests::start))
        .route("/tests/{id}/answer", post(tests::answer))
        .route("/tests/{id}/submit", post(tests::submit))
        .route("/tests/{id}/expire", post(tests::expire))
        .route("/tests/{id}/integrity-events", post(tests::integrity_events))
        .route("/tests/{id}/results", get(tests::results))
        .route("/tests/{id}/results.export", get(phase4::results_export))
        .route(
            "/tests/{id}/cards-from-mistakes",
            post(phase4::cards_from_mistakes),
        )
        .route("/dev/clock", post(dev_clock::set_clock))
        .route("/dev/clock/advance", post(dev_clock::advance_clock))
        .route("/auth/sign-up", post(auth::sign_up))
        .route("/auth/sign-in", post(auth::sign_in))
        .route("/auth/me", axum::routing::get(auth::me))
        .route("/auth/verify", post(auth::verify_email))
        .route("/auth/password-reset", post(auth::request_password_reset))
        .route("/auth/password-reset/confirm", post(auth::confirm_password_reset))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/logout-all", post(auth::logout_all))
        .route("/auth/delete-account", post(auth::delete_account))
        .route("/auth/link-local", post(auth::link_local_data))
        .route("/sync/status", axum::routing::get(sync::status))
        .route("/sync/pull", post(sync::pull))
        .route("/sync/push", post(sync::push))
        .route("/credits/balance", axum::routing::get(credits::balance))
        .route("/credits/ledger", axum::routing::get(credits::ledger))
        .route("/credits/ledger.csv", axum::routing::get(credits::ledger_csv))
        .route(
            "/credits/auto-reload",
            axum::routing::put(credits::auto_reload),
        )
        .route("/credits/topup", post(credits::topup))
        .route("/credits/admin/adjust", post(credits::admin_adjust))
        .route("/export", axum::routing::get(export::export_data))
        .route("/exports/deck", get(phase3::deck))
        .route("/tutor/sessions", get(tutor::list).post(tutor::start))
        .route("/tutor/sessions/{id}", get(tutor::get_one))
        .route("/tutor/sessions/{id}/act", post(tutor::act))
        .route("/tutor/sessions/{id}/answer", post(tutor::answer))
        .route("/tutor/sessions/{id}/restart", post(tutor::restart))
        .route("/tutor/sessions/{id}/chat", post(tutor::chat))
        .route(
            "/tutor/sessions/{id}/simulate-block",
            post(tutor::simulate_block),
        )
        .route("/tutor/sessions/{id}/journal", post(crate::experience::create_journal))
        .route("/journal", get(crate::experience::list_journal))
        .route(
            "/learner-goals",
            get(crate::experience::list_goals).post(crate::experience::create_goal),
        )
        .route(
            "/learner-goals/{id}",
            axum::routing::patch(crate::experience::patch_goal).delete(crate::experience::delete_goal),
        )
        .route("/learning/concepts", get(crate::experience::learning_concepts))
        .route("/learning/learned", get(crate::experience::learning_learned))
        .route(
            "/saved-questions",
            get(crate::experience::list_saved).post(crate::experience::save_question),
        )
        .route(
            "/saved-questions/by-question/{question_id}",
            get(crate::experience::saved_by_question),
        )
        .route(
            "/saved-questions/{id}",
            axum::routing::patch(crate::experience::patch_saved).delete(crate::experience::delete_saved),
        )
        .route("/saved-questions/{id}/chat", post(crate::experience::chat_saved))
}
