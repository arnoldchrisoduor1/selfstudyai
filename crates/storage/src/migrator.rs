use sea_orm_migration::prelude::*;

pub struct Migration001Init;

impl MigrationName for Migration001Init {
    fn name(&self) -> &str {
        "m20241116_001_init"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration001Init {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            CREATE TABLE local_profile (
                id TEXT NOT NULL PRIMARY KEY,
                display_name TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE subjects (
                id TEXT NOT NULL PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE goals (
                id TEXT NOT NULL PRIMARY KEY,
                subject_id TEXT NOT NULL REFERENCES subjects(id),
                title TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE sources (
                id TEXT NOT NULL PRIMARY KEY,
                subject_id TEXT NOT NULL REFERENCES subjects(id),
                title TEXT NOT NULL,
                kind TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE chunks (
                id TEXT NOT NULL PRIMARY KEY,
                source_id TEXT NOT NULL REFERENCES sources(id),
                body TEXT NOT NULL,
                position INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE settings (
                id TEXT NOT NULL PRIMARY KEY,
                setting_key TEXT NOT NULL UNIQUE,
                value TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS chunks;
            DROP TABLE IF EXISTS sources;
            DROP TABLE IF EXISTS goals;
            DROP TABLE IF EXISTS settings;
            DROP TABLE IF EXISTS subjects;
            DROP TABLE IF EXISTS local_profile;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration002IngestSearch;

impl MigrationName for Migration002IngestSearch {
    fn name(&self) -> &str {
        "m20241116_002_ingest_search"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration002IngestSearch {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            CREATE TABLE sources_new (
                id TEXT NOT NULL PRIMARY KEY,
                subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                kind TEXT NOT NULL,
                file_name TEXT NOT NULL DEFAULT '',
                content_hash TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'pending',
                error TEXT,
                progress INTEGER NOT NULL DEFAULT 0,
                needs_reembed INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            INSERT INTO sources_new (
                id, subject_id, title, kind, file_name, content_hash, status,
                error, progress, needs_reembed, created_at, updated_at
            )
            SELECT
                id, subject_id, title, kind, '', '', 'ready',
                NULL, 100, 0, created_at, updated_at
            FROM sources;

            DROP TABLE sources;
            ALTER TABLE sources_new RENAME TO sources;

            CREATE UNIQUE INDEX idx_sources_subject_hash
                ON sources(subject_id, content_hash)
                WHERE content_hash != '';

            CREATE TABLE topics (
                id TEXT NOT NULL PRIMARY KEY,
                source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
                parent_id TEXT REFERENCES topics(id) ON DELETE CASCADE,
                title TEXT NOT NULL,
                position INTEGER NOT NULL,
                is_core INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE INDEX idx_topics_source ON topics(source_id);

            CREATE TABLE chunks_new (
                id TEXT NOT NULL PRIMARY KEY,
                source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
                topic_id TEXT NOT NULL DEFAULT '',
                position INTEGER NOT NULL,
                text TEXT NOT NULL DEFAULT '',
                token_count INTEGER NOT NULL DEFAULT 0,
                page_ref TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            INSERT INTO chunks_new (
                id, source_id, topic_id, position, text, token_count, page_ref, created_at, updated_at
            )
            SELECT
                id, source_id, '', position, body, 0, NULL, created_at, updated_at
            FROM chunks;

            DROP TABLE chunks;
            ALTER TABLE chunks_new RENAME TO chunks;

            CREATE INDEX idx_chunks_source ON chunks(source_id);
            CREATE INDEX idx_chunks_topic ON chunks(topic_id);

            CREATE TABLE chunk_embeddings (
                id TEXT NOT NULL PRIMARY KEY,
                chunk_id TEXT NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
                provider_model TEXT NOT NULL,
                dimensions INTEGER NOT NULL,
                vector BLOB NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE UNIQUE INDEX idx_chunk_embeddings_chunk_model
                ON chunk_embeddings(chunk_id, provider_model);

            CREATE TABLE ai_providers (
                id TEXT NOT NULL PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                base_url TEXT,
                api_key TEXT,
                chat_model TEXT NOT NULL,
                embedding_model TEXT NOT NULL,
                embedding_dimensions INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE VIRTUAL TABLE chunks_fts USING fts5(
                chunk_id UNINDEXED,
                source_id UNINDEXED,
                topic_id UNINDEXED,
                text,
                tokenize = 'porter'
            );
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS chunks_fts;
            DROP TABLE IF EXISTS ai_providers;
            DROP TABLE IF EXISTS chunk_embeddings;
            DROP TABLE IF EXISTS topics;

            CREATE TABLE chunks_old (
                id TEXT NOT NULL PRIMARY KEY,
                source_id TEXT NOT NULL,
                body TEXT NOT NULL,
                position INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            INSERT INTO chunks_old (id, source_id, body, position, created_at, updated_at)
            SELECT id, source_id, text, position, created_at, updated_at FROM chunks;
            DROP TABLE chunks;
            ALTER TABLE chunks_old RENAME TO chunks;

            CREATE TABLE sources_old (
                id TEXT NOT NULL PRIMARY KEY,
                subject_id TEXT NOT NULL,
                title TEXT NOT NULL,
                kind TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            INSERT INTO sources_old (id, subject_id, title, kind, created_at, updated_at)
            SELECT id, subject_id, title, kind, created_at, updated_at FROM sources;
            DROP TABLE sources;
            ALTER TABLE sources_old RENAME TO sources;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration003Questions;

impl MigrationName for Migration003Questions {
    fn name(&self) -> &str {
        "m20241116_003_questions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration003Questions {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            CREATE TABLE questions (
                id TEXT NOT NULL PRIMARY KEY,
                subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
                source_id TEXT REFERENCES sources(id) ON DELETE SET NULL,
                topic_id TEXT REFERENCES topics(id) ON DELETE SET NULL,
                kind TEXT NOT NULL,
                cognitive_level TEXT NOT NULL,
                stem TEXT NOT NULL,
                options TEXT,
                correct_option TEXT,
                model_answer TEXT,
                explanation TEXT,
                grounding TEXT NOT NULL,
                citations TEXT NOT NULL,
                is_gold INTEGER NOT NULL DEFAULT 0,
                gold_status TEXT NOT NULL DEFAULT 'none',
                status TEXT NOT NULL DEFAULT 'active',
                generated_by TEXT,
                prompt_version TEXT,
                created_at TEXT NOT NULL
            );

            CREATE INDEX idx_questions_subject ON questions(subject_id);
            CREATE INDEX idx_questions_topic ON questions(topic_id);
            CREATE INDEX idx_questions_gold ON questions(gold_status);
            CREATE INDEX idx_questions_status ON questions(status);

            CREATE TABLE study_sessions (
                id TEXT NOT NULL PRIMARY KEY,
                subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
                scope TEXT NOT NULL,
                grounding_mode TEXT NOT NULL,
                burst_size INTEGER NOT NULL,
                started_at TEXT NOT NULL,
                ended_at TEXT
            );

            CREATE INDEX idx_study_sessions_subject ON study_sessions(subject_id);

            CREATE TABLE session_questions (
                id TEXT NOT NULL PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES study_sessions(id) ON DELETE CASCADE,
                question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
                burst_index INTEGER NOT NULL,
                position INTEGER NOT NULL
            );

            CREATE INDEX idx_session_questions_session ON session_questions(session_id);
            CREATE UNIQUE INDEX idx_session_questions_unique
                ON session_questions(session_id, question_id);

            CREATE TABLE attempts (
                id TEXT NOT NULL PRIMARY KEY,
                question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
                session_id TEXT NOT NULL REFERENCES study_sessions(id) ON DELETE CASCADE,
                answer_text TEXT,
                selected_option TEXT,
                score REAL NOT NULL,
                verdict TEXT NOT NULL,
                feedback TEXT NOT NULL,
                graded_by TEXT NOT NULL,
                confidence REAL,
                original_score REAL,
                original_verdict TEXT,
                time_taken_ms INTEGER,
                created_at TEXT NOT NULL
            );

            CREATE INDEX idx_attempts_session ON attempts(session_id);
            CREATE INDEX idx_attempts_question ON attempts(question_id);

            CREATE TABLE usage_events (
                id TEXT NOT NULL PRIMARY KEY,
                provider TEXT NOT NULL,
                model TEXT NOT NULL,
                kind TEXT NOT NULL,
                tokens_in INTEGER NOT NULL DEFAULT 0,
                tokens_out INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE INDEX idx_usage_events_created ON usage_events(created_at);

            CREATE TABLE web_search_providers (
                id TEXT NOT NULL PRIMARY KEY,
                name TEXT NOT NULL,
                endpoint TEXT NOT NULL,
                api_key TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS attempts;
            DROP TABLE IF EXISTS session_questions;
            DROP TABLE IF EXISTS study_sessions;
            DROP TABLE IF EXISTS questions;
            DROP TABLE IF EXISTS usage_events;
            DROP TABLE IF EXISTS web_search_providers;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration004Learning;

impl MigrationName for Migration004Learning {
    fn name(&self) -> &str {
        "m20241116_004_learning"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration004Learning {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            ALTER TABLE study_sessions ADD COLUMN mode TEXT NOT NULL DEFAULT 'practice';
            ALTER TABLE session_questions ADD COLUMN item_kind TEXT NOT NULL DEFAULT 'new';

            CREATE TABLE tests (
                id TEXT NOT NULL PRIMARY KEY,
                subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
                config TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'draft',
                started_at TEXT,
                submitted_at TEXT,
                time_limit_s INTEGER,
                score REAL,
                pass INTEGER,
                integrity_status TEXT NOT NULL DEFAULT 'unverified',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX idx_tests_subject ON tests(subject_id);
            CREATE INDEX idx_tests_status ON tests(status);

            CREATE TABLE attempts_new (
                id TEXT NOT NULL PRIMARY KEY,
                question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
                session_id TEXT REFERENCES study_sessions(id) ON DELETE CASCADE,
                test_id TEXT REFERENCES tests(id) ON DELETE CASCADE,
                answer_text TEXT,
                selected_option TEXT,
                score REAL NOT NULL,
                verdict TEXT NOT NULL,
                feedback TEXT NOT NULL,
                graded_by TEXT NOT NULL,
                confidence REAL,
                original_score REAL,
                original_verdict TEXT,
                time_taken_ms INTEGER,
                created_at TEXT NOT NULL
            );
            INSERT INTO attempts_new (
                id, question_id, session_id, test_id, answer_text, selected_option,
                score, verdict, feedback, graded_by, confidence, original_score,
                original_verdict, time_taken_ms, created_at
            )
            SELECT
                id, question_id, session_id, NULL, answer_text, selected_option,
                score, verdict, feedback, graded_by, confidence, original_score,
                original_verdict, time_taken_ms, created_at
            FROM attempts;
            DROP TABLE attempts;
            ALTER TABLE attempts_new RENAME TO attempts;
            CREATE INDEX idx_attempts_session ON attempts(session_id);
            CREATE INDEX idx_attempts_question ON attempts(question_id);
            CREATE INDEX idx_attempts_test ON attempts(test_id);

            CREATE TABLE card_states (
                id TEXT NOT NULL PRIMARY KEY,
                question_id TEXT NOT NULL UNIQUE REFERENCES questions(id) ON DELETE CASCADE,
                due TEXT NOT NULL,
                stability REAL NOT NULL DEFAULT 0,
                difficulty REAL NOT NULL DEFAULT 0,
                state TEXT NOT NULL DEFAULT 'new',
                reps INTEGER NOT NULL DEFAULT 0,
                lapses INTEGER NOT NULL DEFAULT 0,
                last_review TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX idx_card_states_due ON card_states(due);
            CREATE INDEX idx_card_states_state ON card_states(state);

            CREATE TABLE review_logs (
                id TEXT NOT NULL PRIMARY KEY,
                question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
                attempt_id TEXT NOT NULL REFERENCES attempts(id) ON DELETE CASCADE,
                rating TEXT NOT NULL,
                state_before TEXT NOT NULL,
                state_after TEXT NOT NULL,
                scheduled_days REAL NOT NULL,
                elapsed_days REAL NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX idx_review_logs_question ON review_logs(question_id);
            CREATE INDEX idx_review_logs_attempt ON review_logs(attempt_id);

            CREATE TABLE points_ledger (
                id TEXT NOT NULL PRIMARY KEY,
                amount INTEGER NOT NULL,
                reason TEXT NOT NULL,
                attempt_id TEXT,
                test_id TEXT,
                multiplier_breakdown TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE UNIQUE INDEX idx_points_ledger_attempt_award
                ON points_ledger(attempt_id, reason)
                WHERE attempt_id IS NOT NULL;
            CREATE INDEX idx_points_ledger_created ON points_ledger(created_at);

            CREATE TABLE daily_activity (
                id TEXT NOT NULL PRIMARY KEY,
                date TEXT NOT NULL UNIQUE,
                questions_answered INTEGER NOT NULL DEFAULT 0,
                points_earned INTEGER NOT NULL DEFAULT 0,
                minutes_studied INTEGER NOT NULL DEFAULT 0,
                goal_met INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE test_questions (
                id TEXT NOT NULL PRIMARY KEY,
                test_id TEXT NOT NULL REFERENCES tests(id) ON DELETE CASCADE,
                question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
                position INTEGER NOT NULL
            );
            CREATE UNIQUE INDEX idx_test_questions_unique ON test_questions(test_id, question_id);
            CREATE INDEX idx_test_questions_test ON test_questions(test_id);

            CREATE TABLE integrity_events (
                id TEXT NOT NULL PRIMARY KEY,
                test_id TEXT NOT NULL REFERENCES tests(id) ON DELETE CASCADE,
                kind TEXT NOT NULL,
                at TEXT NOT NULL,
                meta TEXT NOT NULL
            );
            CREATE INDEX idx_integrity_events_test ON integrity_events(test_id);
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS integrity_events;
            DROP TABLE IF EXISTS test_questions;
            DROP TABLE IF EXISTS tests;
            DROP TABLE IF EXISTS daily_activity;
            DROP TABLE IF EXISTS points_ledger;
            DROP TABLE IF EXISTS review_logs;
            DROP TABLE IF EXISTS card_states;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration005AccountsSync;

impl MigrationName for Migration005AccountsSync {
    fn name(&self) -> &str {
        "m20241117_005_accounts_sync"
    }
}

fn sync_meta_alters(table: &str) -> String {
    format!(
        "ALTER TABLE {table} ADD COLUMN user_id TEXT;\n\
         ALTER TABLE {table} ADD COLUMN version INTEGER NOT NULL DEFAULT 1;\n\
         ALTER TABLE {table} ADD COLUMN deleted_at TEXT;\n"
    )
}

#[async_trait::async_trait]
impl MigrationTrait for Migration005AccountsSync {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        let mut sql = String::new();
        for table in [
            "local_profile",
            "subjects",
            "goals",
            "sources",
            "chunks",
            "settings",
            "topics",
            "chunk_embeddings",
            "ai_providers",
            "questions",
            "study_sessions",
            "session_questions",
            "web_search_providers",
            "tests",
            "test_questions",
            "integrity_events",
            "review_logs",
            "points_ledger",
            "daily_activity",
        ] {
            sql.push_str(&sync_meta_alters(table));
        }
        for table in ["attempts", "usage_events"] {
            sql.push_str(&sync_meta_alters(table));
        }
        sql.push_str(
            r#"
            CREATE TABLE users (
                id TEXT NOT NULL PRIMARY KEY,
                email TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                email_verified INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                deleted_at TEXT
            );

            CREATE TABLE auth_sessions (
                id TEXT NOT NULL PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                token_hash TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                user_agent TEXT,
                ip_hint TEXT,
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL,
                revoked_at TEXT
            );
            CREATE INDEX idx_auth_sessions_user ON auth_sessions(user_id);

            CREATE TABLE email_tokens (
                id TEXT NOT NULL PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                kind TEXT NOT NULL,
                token_hash TEXT NOT NULL,
                expires_at TEXT NOT NULL,
                used_at TEXT,
                created_at TEXT NOT NULL
            );
            CREATE INDEX idx_email_tokens_user ON email_tokens(user_id);

            CREATE TABLE sync_cursors (
                user_id TEXT NOT NULL,
                device_id TEXT NOT NULL,
                cursor TEXT NOT NULL,
                last_sync_at TEXT NOT NULL,
                PRIMARY KEY (user_id, device_id)
            );

            CREATE TABLE credits_ledger (
                id TEXT NOT NULL PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                amount INTEGER NOT NULL,
                kind TEXT NOT NULL,
                reference TEXT,
                created_at TEXT NOT NULL
            );
            CREATE INDEX idx_credits_ledger_user ON credits_ledger(user_id);
            CREATE INDEX idx_credits_ledger_created ON credits_ledger(created_at);

            CREATE TABLE credit_reservations (
                id TEXT NOT NULL PRIMARY KEY,
                user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                amount INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                settled_at TEXT,
                released_at TEXT
            );
            CREATE INDEX idx_credit_reservations_user ON credit_reservations(user_id);

            CREATE TABLE stored_files (
                content_hash TEXT NOT NULL PRIMARY KEY,
                user_id TEXT NOT NULL,
                path TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX idx_stored_files_user ON stored_files(user_id);

            CREATE TABLE rate_limit_buckets (
                bucket_key TEXT NOT NULL PRIMARY KEY,
                count INTEGER NOT NULL DEFAULT 0,
                window_start TEXT NOT NULL
            );
            "#,
        );
        db.execute_unprepared(&sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS rate_limit_buckets;
            DROP TABLE IF EXISTS stored_files;
            DROP TABLE IF EXISTS credit_reservations;
            DROP TABLE IF EXISTS credits_ledger;
            DROP TABLE IF EXISTS sync_cursors;
            DROP TABLE IF EXISTS email_tokens;
            DROP TABLE IF EXISTS auth_sessions;
            DROP TABLE IF EXISTS users;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration006Foundations;

impl MigrationName for Migration006Foundations {
    fn name(&self) -> &str {
        "m20241121_006_foundations"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration006Foundations {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            CREATE TABLE idempotency_keys (
                id TEXT NOT NULL PRIMARY KEY,
                scope TEXT NOT NULL,
                idempotency_key TEXT NOT NULL,
                request_hash TEXT NOT NULL,
                status_code INTEGER NOT NULL,
                response_body TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                UNIQUE (scope, idempotency_key)
            );

            CREATE TABLE feature_flags (
                name TEXT NOT NULL PRIMARY KEY,
                enabled INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE feature_flag_overrides (
                user_id TEXT NOT NULL,
                name TEXT NOT NULL,
                enabled INTEGER NOT NULL,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (user_id, name)
            );

            INSERT INTO feature_flags (name, enabled, updated_at) VALUES
                ('openapi_export', 0, '1970-01-01T00:00:00Z'),
                ('jobs', 0, '1970-01-01T00:00:00Z'),
                ('audit_log', 0, '1970-01-01T00:00:00Z'),
                ('outbox', 0, '1970-01-01T00:00:00Z');

            CREATE TABLE jobs (
                id TEXT NOT NULL PRIMARY KEY,
                user_id TEXT,
                kind TEXT NOT NULL,
                status TEXT NOT NULL,
                progress INTEGER NOT NULL,
                error TEXT,
                resource_table TEXT,
                resource_id TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                finished_at TEXT
            );
            CREATE INDEX idx_jobs_resource ON jobs (resource_table, resource_id);

            CREATE TABLE audit_log (
                id TEXT NOT NULL PRIMARY KEY,
                user_id TEXT,
                action TEXT NOT NULL,
                target_id TEXT,
                ip TEXT,
                user_agent TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX idx_audit_log_user_created ON audit_log (user_id, created_at);

            CREATE TABLE outbox (
                id TEXT NOT NULL PRIMARY KEY,
                user_id TEXT,
                event_type TEXT NOT NULL,
                payload TEXT NOT NULL,
                created_at TEXT NOT NULL,
                delivered_at TEXT
            );
            CREATE INDEX idx_outbox_delivered_created ON outbox (delivered_at, created_at);
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS outbox;
            DROP TABLE IF EXISTS audit_log;
            DROP TABLE IF EXISTS jobs;
            DROP TABLE IF EXISTS feature_flag_overrides;
            DROP TABLE IF EXISTS feature_flags;
            DROP TABLE IF EXISTS idempotency_keys;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration007SourceMetadata;

impl MigrationName for Migration007SourceMetadata {
    fn name(&self) -> &str {
        "m20241121_007_source_metadata"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration007SourceMetadata {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            ALTER TABLE sources ADD COLUMN bytes INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE sources ADD COLUMN page_count INTEGER;
            ALTER TABLE sources ADD COLUMN author TEXT;
            INSERT INTO feature_flags (name, enabled, updated_at)
            VALUES ('source_metadata', 0, '1970-01-01T00:00:00Z');
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DELETE FROM feature_flags WHERE name = 'source_metadata';
            ALTER TABLE sources DROP COLUMN author;
            ALTER TABLE sources DROP COLUMN page_count;
            ALTER TABLE sources DROP COLUMN bytes;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration008Phase2;

impl MigrationName for Migration008Phase2 {
    fn name(&self) -> &str {
        "m20241121_008_phase2"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration008Phase2 {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            INSERT INTO feature_flags (name, enabled, updated_at) VALUES
                ('import_history', 0, '1970-01-01T00:00:00Z'),
                ('url_import', 0, '1970-01-01T00:00:00Z'),
                ('ingest_stages', 0, '1970-01-01T00:00:00Z'),
                ('subject_taxonomy', 0, '1970-01-01T00:00:00Z'),
                ('review_load', 0, '1970-01-01T00:00:00Z'),
                ('fsrs_model', 0, '1970-01-01T00:00:00Z');

            CREATE TABLE source_stages (
                source_id TEXT NOT NULL,
                name TEXT NOT NULL,
                status TEXT NOT NULL,
                error TEXT,
                position INTEGER NOT NULL,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (source_id, name)
            );
            CREATE INDEX idx_source_stages_position ON source_stages (source_id, position);

            ALTER TABLE sources ADD COLUMN cancel_requested INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE sources ADD COLUMN generate_questions INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE sources ADD COLUMN ocr_requested INTEGER NOT NULL DEFAULT 0;

            ALTER TABLE subjects ADD COLUMN category TEXT;
            ALTER TABLE subjects ADD COLUMN level TEXT;
            ALTER TABLE subjects ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            ALTER TABLE subjects DROP COLUMN archived;
            ALTER TABLE subjects DROP COLUMN level;
            ALTER TABLE subjects DROP COLUMN category;
            ALTER TABLE sources DROP COLUMN ocr_requested;
            ALTER TABLE sources DROP COLUMN generate_questions;
            ALTER TABLE sources DROP COLUMN cancel_requested;
            DROP TABLE IF EXISTS source_stages;
            DELETE FROM settings WHERE setting_key IN (
                'fsrs_weights', 'maximum_interval_days', 'schedule_updated_at', 'fsrs_auto_tune'
            ) OR setting_key LIKE '%:maximum_interval_days';
            DELETE FROM feature_flags WHERE name IN (
                'import_history', 'url_import', 'ingest_stages',
                'subject_taxonomy', 'review_load', 'fsrs_model'
            );
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration013TopicStudyFlags;

impl MigrationName for Migration013TopicStudyFlags {
    fn name(&self) -> &str {
        "m20251215_013_topic_study_flags"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration013TopicStudyFlags {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            ALTER TABLE topics ADD COLUMN role TEXT NOT NULL DEFAULT 'core';
            ALTER TABLE topics ADD COLUMN include_in_study INTEGER NOT NULL DEFAULT 1;
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            ALTER TABLE topics DROP COLUMN include_in_study;
            ALTER TABLE topics DROP COLUMN role;
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(Migration001Init),
            Box::new(Migration002IngestSearch),
            Box::new(Migration003Questions),
            Box::new(Migration004Learning),
            Box::new(Migration005AccountsSync),
            Box::new(Migration006Foundations),
            Box::new(Migration007SourceMetadata),
            Box::new(Migration008Phase2),
            Box::new(Migration009Phase3),
            Box::new(Migration010Phase4),
            Box::new(Migration011Phase5),
            Box::new(Migration012Tutor),
            Box::new(Migration013TopicStudyFlags),
            Box::new(Migration014TutorExperience),
        ]
    }
}

pub struct Migration014TutorExperience;

impl MigrationName for Migration014TutorExperience {
    fn name(&self) -> &str {
        "m20241201_014_tutor_experience"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration014TutorExperience {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            CREATE TABLE IF NOT EXISTS tutor_lessons (
                id TEXT PRIMARY KEY NOT NULL,
                topic_id TEXT NOT NULL,
                section_key TEXT NOT NULL,
                prompt_version TEXT NOT NULL,
                title TEXT NOT NULL,
                body_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_tutor_lessons_key ON tutor_lessons (topic_id, section_key, prompt_version);

            CREATE TABLE IF NOT EXISTS learning_events (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT,
                subject_id TEXT NOT NULL,
                topic_id TEXT,
                concept TEXT NOT NULL,
                detail TEXT,
                source TEXT NOT NULL,
                outcome TEXT NOT NULL,
                question_id TEXT,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_learning_events_subject ON learning_events (subject_id, created_at);

            CREATE TABLE IF NOT EXISTS lesson_journal (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT,
                session_id TEXT NOT NULL,
                subject_id TEXT NOT NULL,
                topic_id TEXT NOT NULL,
                felt TEXT NOT NULL DEFAULT '',
                improve TEXT NOT NULL DEFAULT '',
                direction TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_lesson_journal_topic ON lesson_journal (subject_id, topic_id, created_at);

            CREATE TABLE IF NOT EXISTS learner_goals (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT,
                scope TEXT NOT NULL,
                subject_id TEXT,
                topic_id TEXT,
                text TEXT NOT NULL,
                active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS saved_questions (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT,
                question_id TEXT NOT NULL,
                subject_id TEXT NOT NULL,
                session_id TEXT,
                user_answer TEXT,
                correct INTEGER,
                note TEXT,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_saved_questions_question ON saved_questions (question_id);

            CREATE TABLE IF NOT EXISTS seen_questions (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT,
                subject_id TEXT NOT NULL,
                topic_id TEXT,
                hash TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_seen_questions_subject ON seen_questions (subject_id, hash);

            INSERT INTO feature_flags (name, enabled, updated_at) VALUES
                ('tutor_lesson_plan', 1, '1970-01-01T00:00:00Z'),
                ('web_enrichment', 0, '1970-01-01T00:00:00Z');
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS seen_questions;
            DROP TABLE IF EXISTS saved_questions;
            DROP TABLE IF EXISTS learner_goals;
            DROP TABLE IF EXISTS lesson_journal;
            DROP TABLE IF EXISTS learning_events;
            DROP TABLE IF EXISTS tutor_lessons;
            DELETE FROM feature_flags WHERE name IN ('tutor_lesson_plan', 'web_enrichment');
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration012Tutor;

impl MigrationName for Migration012Tutor {
    fn name(&self) -> &str {
        "m20241125_012_tutor"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration012Tutor {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            CREATE TABLE IF NOT EXISTS tutor_sessions (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT,
                subject_id TEXT NOT NULL,
                topic_id TEXT NOT NULL,
                run_id TEXT NOT NULL,
                step INTEGER NOT NULL DEFAULT 0,
                last_action_id TEXT,
                last_effects_json TEXT NOT NULL DEFAULT '[]',
                state_json TEXT NOT NULL DEFAULT '{}',
                credit_used INTEGER NOT NULL DEFAULT 0,
                credit_blocked INTEGER NOT NULL DEFAULT 0,
                last_activity_at TEXT NOT NULL,
                ended_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tutor_topic_runs (
                id TEXT PRIMARY KEY NOT NULL,
                user_id TEXT,
                subject_id TEXT NOT NULL,
                topic_id TEXT NOT NULL,
                run_id TEXT NOT NULL,
                needs_review INTEGER NOT NULL DEFAULT 0,
                learner_state_json TEXT NOT NULL DEFAULT '{}',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tutor_messages (
                id TEXT PRIMARY KEY NOT NULL,
                session_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                chunk_id TEXT,
                streaming_finished INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tutor_chunks (
                id TEXT PRIMARY KEY NOT NULL,
                session_id TEXT NOT NULL,
                outline_index INTEGER NOT NULL,
                provenance TEXT NOT NULL,
                text TEXT NOT NULL,
                citation_json TEXT NOT NULL DEFAULT '{}',
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tutor_sessions_user ON tutor_sessions (user_id, last_activity_at);
            CREATE INDEX IF NOT EXISTS idx_tutor_messages_session ON tutor_messages (session_id, created_at);
            CREATE INDEX IF NOT EXISTS idx_tutor_runs_topic ON tutor_topic_runs (subject_id, topic_id);

            ALTER TABLE attempts ADD COLUMN source TEXT;
            ALTER TABLE attempts ADD COLUMN topic_id TEXT;
            ALTER TABLE attempts ADD COLUMN run_id TEXT;
            ALTER TABLE attempts ADD COLUMN covers_chunk_id TEXT;
            ALTER TABLE attempts ADD COLUMN provenance TEXT;

            INSERT INTO settings (id, setting_key, value, created_at, updated_at) VALUES
                ('sys-tutor-chunk-words', 'learning_tutor_chunk_words', '125', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z'),
                ('sys-tutor-check-every', 'learning_tutor_check_every', '3', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z'),
                ('sys-tutor-max-reteach', 'learning_tutor_max_reteach', '2', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z'),
                ('sys-tutor-max-depth', 'learning_tutor_max_depth', '3', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z'),
                ('sys-tutor-app-thresh', 'learning_tutor_application_threshold', '0.7', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z'),
                ('sys-tutor-daily-cap', 'learning_tutor_daily_points_cap', '75', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z'),
                ('sys-tutor-session-cap', 'learning_tutor_session_credit_cap', '25', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z'),
                ('sys-tutor-idle-days', 'learning_tutor_idle_days', '7', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z');

            INSERT INTO feature_flags (name, enabled, updated_at) VALUES
                ('tutor_mode', 0, '1970-01-01T00:00:00Z');
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS tutor_chunks;
            DROP TABLE IF EXISTS tutor_messages;
            DROP TABLE IF EXISTS tutor_topic_runs;
            DROP TABLE IF EXISTS tutor_sessions;
            DELETE FROM settings WHERE setting_key LIKE 'learning_tutor_%';
            DELETE FROM feature_flags WHERE name = 'tutor_mode';
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration009Phase3;

impl MigrationName for Migration009Phase3 {
    fn name(&self) -> &str {
        "m20241122_009_phase3"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration009Phase3 {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            INSERT INTO feature_flags (name, enabled, updated_at) VALUES
                ('flashcard_ratings', 0, '1970-01-01T00:00:00Z'),
                ('exam_plan', 0, '1970-01-01T00:00:00Z'),
                ('curriculum', 0, '1970-01-01T00:00:00Z'),
                ('gold_stats', 0, '1970-01-01T00:00:00Z'),
                ('knowledge_score', 0, '1970-01-01T00:00:00Z'),
                ('retention_series', 0, '1970-01-01T00:00:00Z'),
                ('deck_export', 0, '1970-01-01T00:00:00Z');

            CREATE TABLE card_buries (
                user_id TEXT NOT NULL DEFAULT '',
                question_id TEXT NOT NULL,
                buried_until TEXT NOT NULL,
                PRIMARY KEY (user_id, question_id)
            );

            ALTER TABLE subjects ADD COLUMN exam_on TEXT;
            ALTER TABLE questions ADD COLUMN gold_at TEXT;
            UPDATE questions SET gold_at = created_at WHERE is_gold = 1 AND gold_at IS NULL;
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            ALTER TABLE questions DROP COLUMN gold_at;
            ALTER TABLE subjects DROP COLUMN exam_on;
            DROP TABLE IF EXISTS card_buries;
            DELETE FROM feature_flags WHERE name IN (
                'flashcard_ratings', 'exam_plan', 'curriculum', 'gold_stats',
                'knowledge_score', 'retention_series', 'deck_export'
            );
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration010Phase4;

impl MigrationName for Migration010Phase4 {
    fn name(&self) -> &str {
        "m20241122_010_phase4"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration010Phase4 {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            INSERT INTO feature_flags (name, enabled, updated_at) VALUES
                ('inference_mode', 0, '1970-01-01T00:00:00Z'),
                ('quiz_sessions', 0, '1970-01-01T00:00:00Z'),
                ('test_list', 0, '1970-01-01T00:00:00Z'),
                ('exam_transcript', 0, '1970-01-01T00:00:00Z'),
                ('streak_milestones', 0, '1970-01-01T00:00:00Z'),
                ('cited_answers', 0, '1970-01-01T00:00:00Z');

            CREATE TABLE inference_mode (
                user_id TEXT NOT NULL PRIMARY KEY,
                mode TEXT NOT NULL,
                provider_id TEXT,
                updated_at TEXT NOT NULL
            );

            ALTER TABLE tests ADD COLUMN title TEXT;
            ALTER TABLE tests ADD COLUMN format TEXT NOT NULL DEFAULT 'full_exam';
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            ALTER TABLE tests DROP COLUMN format;
            ALTER TABLE tests DROP COLUMN title;
            DROP TABLE IF EXISTS inference_mode;
            DELETE FROM feature_flags WHERE name IN (
                'inference_mode', 'quiz_sessions', 'test_list',
                'exam_transcript', 'streak_milestones', 'cited_answers'
            );
            "#,
        )
        .await?;
        Ok(())
    }
}

pub struct Migration011Phase5;

impl MigrationName for Migration011Phase5 {
    fn name(&self) -> &str {
        "m20241122_011_phase5"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration011Phase5 {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            INSERT INTO feature_flags (name, enabled, updated_at) VALUES
                ('sync_status', 0, '1970-01-01T00:00:00Z'),
                ('credits_plan', 0, '1970-01-01T00:00:00Z'),
                ('points_breakdown', 0, '1970-01-01T00:00:00Z'),
                ('study_time', 0, '1970-01-01T00:00:00Z'),
                ('reporting_window', 0, '1970-01-01T00:00:00Z'),
                ('activity_feed', 0, '1970-01-01T00:00:00Z'),
                ('analytics_export', 0, '1970-01-01T00:00:00Z');

            CREATE TABLE credit_plans (
                user_id TEXT NOT NULL PRIMARY KEY,
                tier TEXT NOT NULL DEFAULT 'prepaid',
                reset_at TEXT,
                auto_reload_enabled INTEGER NOT NULL DEFAULT 0,
                auto_reload_threshold INTEGER,
                auto_reload_amount INTEGER
            );
            "#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        db.execute_unprepared(
            r#"
            DROP TABLE IF EXISTS credit_plans;
            DELETE FROM settings WHERE setting_key = 'semester_start' OR setting_key LIKE '%:semester_start';
            DELETE FROM feature_flags WHERE name IN (
                'sync_status', 'credits_plan', 'points_breakdown', 'study_time',
                'reporting_window', 'activity_feed', 'analytics_export'
            );
            "#,
        )
        .await?;
        Ok(())
    }
}
