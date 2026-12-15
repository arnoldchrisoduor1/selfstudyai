use sea_orm::{ConnectionTrait, Statement, Value};

use crate::error::{map_query, StorageError};
use crate::tenant_user_id;
use crate::Store;

fn bury_user() -> String {
    tenant_user_id().unwrap_or_default()
}

fn user_clause() -> (&'static str, Vec<Value>) {
    match tenant_user_id() {
        None => ("user_id IS NULL", Vec::new()),
        Some(id) => ("user_id = ?1", vec![id.into()]),
    }
}

#[derive(Debug, Clone)]
pub struct AttemptFact {
    pub question_id: String,
    pub subject_id: String,
    pub topic_id: Option<String>,
    pub score: f64,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct ReviewFact {
    pub question_id: String,
    pub rating: String,
    pub state_after: String,
    pub elapsed_days: f64,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct TopicFact {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    pub parent_id: Option<String>,
    pub position: i32,
    pub is_core: bool,
}

#[derive(Debug, Clone)]
pub struct GoldFact {
    pub id: String,
    pub subject_id: String,
    pub is_gold: bool,
    pub gold_at: Option<String>,
}

impl Store {
    pub async fn bury_card(&self, question_id: &str, buried_until: &str) -> Result<(), StorageError> {
        let user = bury_user();
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "DELETE FROM card_buries WHERE user_id = ?1 AND question_id = ?2",
                [user.clone().into(), question_id.into()],
            ))
            .await
            .map_err(map_query)?;
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO card_buries (user_id, question_id, buried_until) VALUES (?1, ?2, ?3)",
                [user.into(), question_id.into(), buried_until.into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn active_buries(&self, now: &str) -> Result<Vec<String>, StorageError> {
        let user = bury_user();
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT question_id FROM card_buries WHERE user_id = ?1 AND buried_until > ?2",
                [user.into(), now.into()],
            ))
            .await
            .map_err(map_query)?;
        rows.into_iter()
            .map(|row| row.try_get("", "question_id").map_err(map_query))
            .collect()
    }

    pub async fn set_exam_on(&self, subject_id: &str, exam_on: Option<String>) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE subjects SET exam_on = ?1 WHERE id = ?2",
                [exam_on.into(), subject_id.into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn exam_dates(&self) -> Result<Vec<(String, Option<String>)>, StorageError> {
        let (clause, values) = user_clause();
        let sql = format!("SELECT id, exam_on FROM subjects WHERE deleted_at IS NULL AND {clause}");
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
                row.try_get("", "id").map_err(map_query)?,
                row.try_get("", "exam_on").map_err(map_query)?,
            ));
        }
        Ok(out)
    }

    pub async fn note_gold_at(&self, question_id: &str, was_gold: bool, is_gold: bool) -> Result<(), StorageError> {
        if was_gold == is_gold {
            return Ok(());
        }
        let gold_at: Option<String> = if is_gold { Some(self.now()) } else { None };
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE questions SET gold_at = ?1 WHERE id = ?2",
                [gold_at.into(), question_id.into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn gold_facts(&self) -> Result<Vec<GoldFact>, StorageError> {
        let (clause, values) = user_clause();
        let sql = format!(
            "SELECT id, subject_id, is_gold, gold_at FROM questions WHERE deleted_at IS NULL AND {clause}"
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
            let flag: i64 = row.try_get("", "is_gold").map_err(map_query)?;
            out.push(GoldFact {
                id: row.try_get("", "id").map_err(map_query)?,
                subject_id: row.try_get("", "subject_id").map_err(map_query)?,
                is_gold: flag != 0,
                gold_at: row.try_get("", "gold_at").map_err(map_query)?,
            });
        }
        Ok(out)
    }

    pub async fn attempt_facts(&self) -> Result<Vec<AttemptFact>, StorageError> {
        let (clause, values) = user_clause();
        let sql = format!(
            "SELECT a.question_id, q.subject_id, q.topic_id, a.score, a.created_at FROM attempts a JOIN questions q ON q.id = a.question_id WHERE a.deleted_at IS NULL AND a.{clause}"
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
            let score: f64 = row.try_get("", "score").map_err(map_query)?;
            out.push(AttemptFact {
                question_id: row.try_get("", "question_id").map_err(map_query)?,
                subject_id: row.try_get("", "subject_id").map_err(map_query)?,
                topic_id: row.try_get("", "topic_id").map_err(map_query)?,
                score,
                created_at: row.try_get("", "created_at").map_err(map_query)?,
            });
        }
        Ok(out)
    }

    pub async fn review_facts(&self) -> Result<Vec<ReviewFact>, StorageError> {
        let (clause, values) = user_clause();
        let sql = format!(
            "SELECT question_id, rating, state_after, elapsed_days, created_at FROM review_logs WHERE deleted_at IS NULL AND {clause}"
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
            let elapsed: f64 = row.try_get("", "elapsed_days").map_err(map_query)?;
            out.push(ReviewFact {
                question_id: row.try_get("", "question_id").map_err(map_query)?,
                rating: row.try_get("", "rating").map_err(map_query)?,
                state_after: row.try_get("", "state_after").map_err(map_query)?,
                elapsed_days: elapsed,
                created_at: row.try_get("", "created_at").map_err(map_query)?,
            });
        }
        Ok(out)
    }

    pub async fn topic_facts(&self) -> Result<Vec<TopicFact>, StorageError> {
        let (clause, values) = user_clause();
        let sql = format!(
            "SELECT t.id, s.subject_id, t.title, t.parent_id, t.position, t.is_core FROM topics t JOIN sources s ON s.id = t.source_id WHERE t.deleted_at IS NULL AND s.deleted_at IS NULL AND t.include_in_study = 1 AND t.{clause} ORDER BY CASE WHEN t.parent_id IS NULL THEN 0 ELSE 1 END, t.position, t.id"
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
            let core: i64 = row.try_get("", "is_core").map_err(map_query)?;
            let position: i32 = row.try_get("", "position").map_err(map_query)?;
            out.push(TopicFact {
                id: row.try_get("", "id").map_err(map_query)?,
                subject_id: row.try_get("", "subject_id").map_err(map_query)?,
                title: row.try_get("", "title").map_err(map_query)?,
                parent_id: row.try_get("", "parent_id").map_err(map_query)?,
                position,
                is_core: core != 0,
            });
        }
        Ok(out)
    }

    pub async fn source_count(&self, subject_id: &str) -> Result<i64, StorageError> {
        let (sql, values) = match tenant_user_id() {
            None => (
                "SELECT COUNT(*) AS n FROM sources WHERE deleted_at IS NULL AND user_id IS NULL AND subject_id = ?1",
                vec![subject_id.into()],
            ),
            Some(id) => (
                "SELECT COUNT(*) AS n FROM sources WHERE deleted_at IS NULL AND user_id = ?1 AND subject_id = ?2",
                vec![id.into(), subject_id.into()],
            ),
        };
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(0);
        };
        row.try_get("", "n").map_err(map_query)
    }
}
