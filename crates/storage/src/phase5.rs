use sea_orm::{ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, Set, Statement};
use study_core::{CreditKind, CreditsLedgerEntry};

use crate::entities::sync_cursor;
use crate::error::{map_query, StorageError};
use crate::tenant_user_id;
use crate::Store;

fn tenant_clause() -> (&'static str, Vec<sea_orm::Value>) {
    match tenant_user_id() {
        None => ("user_id IS NULL", Vec::new()),
        Some(id) => ("user_id = ?1", vec![id.into()]),
    }
}

#[derive(Debug, Clone)]
pub struct SyncCursorRow {
    pub user_id: String,
    pub device_id: String,
    pub cursor: String,
    pub last_sync_at: String,
}

#[derive(Debug, Clone)]
pub struct CreditPlanRow {
    pub user_id: String,
    pub tier: String,
    pub reset_at: Option<String>,
    pub auto_reload_enabled: bool,
    pub auto_reload_threshold: Option<i64>,
    pub auto_reload_amount: Option<i64>,
}

impl Store {
    pub async fn list_sync_cursors(&self, user_id: &str) -> Result<Vec<SyncCursorRow>, StorageError> {
        let rows = sync_cursor::Entity::find()
            .filter(sync_cursor::Column::UserId.eq(user_id))
            .order_by_desc(sync_cursor::Column::LastSyncAt)
            .order_by_asc(sync_cursor::Column::DeviceId)
            .all(&self.db)
            .await
            .map_err(map_query)?;
        Ok(rows
            .into_iter()
            .map(|row| SyncCursorRow {
                user_id: row.user_id,
                device_id: row.device_id,
                cursor: row.cursor,
                last_sync_at: row.last_sync_at,
            })
            .collect())
    }

    pub async fn upsert_sync_cursor(
        &self,
        user_id: &str,
        device_id: &str,
        cursor: Option<&str>,
        update_cursor: bool,
    ) -> Result<(), StorageError> {
        let now = self.now();
        let existing = sync_cursor::Entity::find()
            .filter(sync_cursor::Column::UserId.eq(user_id))
            .filter(sync_cursor::Column::DeviceId.eq(device_id))
            .one(&self.db)
            .await
            .map_err(map_query)?;
        if let Some(model) = existing {
            let mut active: sync_cursor::ActiveModel = model.into();
            active.last_sync_at = Set(now);
            if update_cursor {
                if let Some(value) = cursor {
                    active.cursor = Set(value.to_owned());
                }
            }
            active.update(&self.db).await.map_err(map_query)?;
        } else {
            let model = sync_cursor::ActiveModel {
                user_id: Set(user_id.to_owned()),
                device_id: Set(device_id.to_owned()),
                cursor: Set(cursor.unwrap_or("").to_owned()),
                last_sync_at: Set(now),
            };
            model.insert(&self.db).await.map_err(map_query)?;
        }
        Ok(())
    }

    pub async fn ledger_line_labels(
        &self,
        entry: &CreditsLedgerEntry,
    ) -> Result<(String, Option<String>), StorageError> {
        let title = ledger_title_for_kind(&entry.kind);
        if entry.kind != CreditKind::Usage.as_str() {
            return Ok((title, None));
        }
        let reference = entry.reference.as_deref().unwrap_or("");
        if let Some(kind) = self.usage_event_kind(reference).await? {
            return Ok((usage_kind_title(&kind), None));
        }
        if let Some(session_id) = parse_session_reference(reference) {
            let detail = self.session_subject_name(session_id).await?;
            return Ok(("Chapter practice generation".into(), detail));
        }
        if reference.starts_with("search:answer") {
            return Ok(("Answer grading".into(), None));
        }
        Ok(("Usage".into(), None))
    }

    async fn usage_event_kind(&self, id: &str) -> Result<Option<String>, StorageError> {
        if id.is_empty() {
            return Ok(None);
        }
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT kind FROM usage_events WHERE id = ?1 AND deleted_at IS NULL",
                [id.into()],
            ))
            .await
            .map_err(map_query)?;
        match row {
            Some(row) => Ok(Some(row.try_get("", "kind").map_err(map_query)?)),
            None => Ok(None),
        }
    }

    async fn session_subject_name(&self, session_id: &str) -> Result<Option<String>, StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT sub.name AS subject_name FROM study_sessions s LEFT JOIN subjects sub ON sub.id = s.subject_id AND sub.deleted_at IS NULL WHERE s.id = ?1",
                [session_id.into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(row.and_then(|row| row.try_get("", "subject_name").ok()))
    }

    pub async fn get_credit_plan(&self, user_id: &str) -> Result<Option<CreditPlanRow>, StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT user_id, tier, reset_at, auto_reload_enabled, auto_reload_threshold, auto_reload_amount FROM credit_plans WHERE user_id = ?1",
                [user_id.into()],
            ))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let enabled: i64 = row.try_get("", "auto_reload_enabled").map_err(map_query)?;
        Ok(Some(CreditPlanRow {
            user_id: row.try_get("", "user_id").map_err(map_query)?,
            tier: row.try_get("", "tier").map_err(map_query)?,
            reset_at: row.try_get("", "reset_at").map_err(map_query)?,
            auto_reload_enabled: enabled != 0,
            auto_reload_threshold: row.try_get("", "auto_reload_threshold").map_err(map_query)?,
            auto_reload_amount: row.try_get("", "auto_reload_amount").map_err(map_query)?,
        }))
    }

    pub async fn attempt_session_lookup(
        &self,
    ) -> Result<
        std::collections::HashMap<String, (Option<String>, Option<String>)>,
        StorageError,
    > {
        let (clause, values) = tenant_clause();
        let sql = format!(
            "SELECT a.id, s.mode, s.ended_at FROM attempts a \
             LEFT JOIN study_sessions s ON s.id = a.session_id \
             WHERE a.{clause}"
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(map_query)?;
        let mut out = std::collections::HashMap::new();
        for row in rows {
            let id: String = row.try_get("", "id").map_err(map_query)?;
            let mode: Option<String> = row.try_get("", "mode").map_err(map_query)?;
            let ended_at: Option<String> = row.try_get("", "ended_at").map_err(map_query)?;
            out.insert(id, (mode, ended_at));
        }
        Ok(out)
    }

    pub async fn review_logs_with_subject(
        &self,
    ) -> Result<Vec<(String, String)>, StorageError> {
        let (clause, values) = tenant_clause();
        let sql = format!(
            "SELECT r.created_at, q.subject_id FROM review_logs r \
             JOIN questions q ON q.id = r.question_id \
             WHERE q.deleted_at IS NULL AND r.{clause} \
             ORDER BY r.created_at"
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(map_query)?;
        let mut out = Vec::new();
        for row in rows {
            out.push((
                row.try_get("", "created_at").map_err(map_query)?,
                row.try_get::<Option<String>>("", "subject_id")
                    .map_err(map_query)?
                    .unwrap_or_default(),
            ));
        }
        Ok(out)
    }

    pub async fn session_attempt_counts(
        &self,
    ) -> Result<std::collections::HashMap<String, u32>, StorageError> {
        let (clause, values) = tenant_clause();
        let sql = format!(
            "SELECT session_id, COUNT(*) AS cnt FROM attempts \
             WHERE session_id IS NOT NULL AND {clause} \
             GROUP BY session_id"
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(map_query)?;
        let mut out = std::collections::HashMap::new();
        for row in rows {
            let session_id: String = row.try_get("", "session_id").map_err(map_query)?;
            let cnt: i64 = row.try_get("", "cnt").map_err(map_query)?;
            out.insert(session_id, cnt as u32);
        }
        Ok(out)
    }

    pub async fn set_credit_plan_auto_reload(
        &self,
        user_id: &str,
        enabled: bool,
        threshold: Option<i64>,
        amount: Option<i64>,
    ) -> Result<CreditPlanRow, StorageError> {
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "DELETE FROM credit_plans WHERE user_id = ?1",
                [user_id.into()],
            ))
            .await
            .map_err(map_query)?;
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO credit_plans (user_id, tier, reset_at, auto_reload_enabled, auto_reload_threshold, auto_reload_amount) VALUES (?1, 'prepaid', NULL, ?2, ?3, ?4)",
                [
                    user_id.into(),
                    (if enabled { 1 } else { 0 }).into(),
                    threshold.into(),
                    amount.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(CreditPlanRow {
            user_id: user_id.to_owned(),
            tier: "prepaid".into(),
            reset_at: None,
            auto_reload_enabled: enabled,
            auto_reload_threshold: threshold,
            auto_reload_amount: amount,
        })
    }

    pub async fn quiz_attempt_facts(&self) -> Result<Vec<QuizAttemptFact>, StorageError> {
        let (clause, values) = tenant_clause();
        let sql = format!(
            "SELECT a.id AS attempt_id, a.question_id AS question_id, \
             q.subject_id AS subject_id, s.name AS subject_name, \
             a.score AS score, a.confidence AS confidence, a.time_taken_ms AS time_taken_ms, \
             a.created_at AS created_at, a.test_id AS test_id, \
             r.rating AS rating, c.difficulty AS difficulty \
             FROM attempts a \
             JOIN questions q ON q.id = a.question_id \
             LEFT JOIN subjects s ON s.id = q.subject_id \
             LEFT JOIN review_logs r ON r.attempt_id = a.id AND r.deleted_at IS NULL \
             LEFT JOIN card_states c ON c.question_id = a.question_id \
             WHERE a.deleted_at IS NULL AND q.deleted_at IS NULL AND a.{clause} \
             ORDER BY a.created_at, a.id"
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(map_query)?;
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for row in rows {
            let attempt_id: String = row.try_get("", "attempt_id").map_err(map_query)?;
            if !seen.insert(attempt_id.clone()) {
                continue;
            }
            let test_id: Option<String> = row.try_get("", "test_id").map_err(map_query)?;
            out.push(QuizAttemptFact {
                attempt_id,
                question_id: row.try_get("", "question_id").map_err(map_query)?,
                subject_id: row
                    .try_get::<Option<String>>("", "subject_id")
                    .map_err(map_query)?
                    .unwrap_or_default(),
                subject_name: row
                    .try_get::<Option<String>>("", "subject_name")
                    .map_err(map_query)?
                    .unwrap_or_else(|| "Subject".into()),
                score: row.try_get("", "score").map_err(map_query)?,
                confidence: row.try_get("", "confidence").map_err(map_query)?,
                time_taken_ms: row.try_get("", "time_taken_ms").map_err(map_query)?,
                rating: row.try_get("", "rating").map_err(map_query)?,
                difficulty: row.try_get("", "difficulty").map_err(map_query)?,
                created_at: row.try_get("", "created_at").map_err(map_query)?,
                in_test: test_id.is_some(),
            });
        }
        Ok(out)
    }
}

#[derive(Debug, Clone)]
pub struct QuizAttemptFact {
    pub attempt_id: String,
    pub question_id: String,
    pub subject_id: String,
    pub subject_name: String,
    pub score: f64,
    pub confidence: Option<f64>,
    pub time_taken_ms: Option<i64>,
    pub rating: Option<String>,
    pub difficulty: Option<f64>,
    pub created_at: String,
    pub in_test: bool,
}

fn ledger_title_for_kind(kind: &str) -> String {
    match kind {
        "topup" => "Top-up".into(),
        "refund" => "Refund".into(),
        "adjustment" => "Adjustment".into(),
        _ => "Usage".into(),
    }
}

fn usage_kind_title(kind: &str) -> String {
    match kind {
        "generation" => "Chapter practice generation".into(),
        "grading" => "Answer grading".into(),
        "embedding" => "Embedding".into(),
        _ => "Usage".into(),
    }
}

fn parse_session_reference(reference: &str) -> Option<&str> {
    let rest = reference.strip_prefix("session:")?;
    let session_id = rest.split(':').next()?;
    if session_id.is_empty() {
        None
    } else {
        Some(session_id)
    }
}
