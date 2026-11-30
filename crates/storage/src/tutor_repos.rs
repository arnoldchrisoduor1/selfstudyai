//! Tutor session, message, chunk, and topic-run persistence. Raw SQL. No `Utc::now()`.

use async_trait::async_trait;
use sea_orm::{ConnectionTrait, Statement, Value};
use study_core::new_id;

use crate::error::{map_query, StorageError};
use crate::Store;

#[derive(Debug, Clone)]
pub struct TutorSessionRow {
    pub id: String,
    pub user_id: Option<String>,
    pub subject_id: String,
    pub topic_id: String,
    pub run_id: String,
    pub step: i64,
    pub last_action_id: Option<String>,
    pub state_json: String,
    pub credit_used: i64,
    pub credit_blocked: bool,
    pub last_activity_at: String,
    pub ended_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct NewTutorSession {
    pub user_id: Option<String>,
    pub subject_id: String,
    pub topic_id: String,
    pub run_id: String,
    pub state_json: String,
    pub last_activity_at: String,
}

#[derive(Debug, Clone)]
pub struct TutorMessageRow {
    pub id: String,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub chunk_id: Option<String>,
    pub streaming_finished: bool,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct TutorChunkRow {
    pub id: String,
    pub session_id: String,
    pub outline_index: i32,
    pub provenance: String,
    pub text: String,
    pub citation_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct TutorTopicRunRow {
    pub subject_id: String,
    pub topic_id: String,
    pub run_id: String,
    pub needs_review: bool,
    pub learner_state_json: String,
}

fn user_sql(user_id: &Option<String>, placeholder: &str) -> String {
    match user_id {
        Some(_) => format!("user_id = {placeholder}"),
        None => "user_id IS NULL".to_owned(),
    }
}

fn row_string(row: &sea_orm::QueryResult, name: &str) -> Result<String, StorageError> {
    row.try_get("", name).map_err(StorageError::Query)
}

fn row_opt_string(row: &sea_orm::QueryResult, name: &str) -> Result<Option<String>, StorageError> {
    row.try_get("", name).map_err(StorageError::Query)
}

fn session_from(row: &sea_orm::QueryResult) -> Result<TutorSessionRow, StorageError> {
    let blocked: i32 = row.try_get("", "credit_blocked").map_err(StorageError::Query)?;
    Ok(TutorSessionRow {
        id: row_string(row, "id")?,
        user_id: row_opt_string(row, "user_id")?,
        subject_id: row_string(row, "subject_id")?,
        topic_id: row_string(row, "topic_id")?,
        run_id: row_string(row, "run_id")?,
        step: row.try_get("", "step").map_err(StorageError::Query)?,
        last_action_id: row_opt_string(row, "last_action_id")?,
        state_json: row_string(row, "state_json")?,
        credit_used: row.try_get("", "credit_used").map_err(StorageError::Query)?,
        credit_blocked: blocked != 0,
        last_activity_at: row_string(row, "last_activity_at")?,
        ended_at: row_opt_string(row, "ended_at")?,
        created_at: row_string(row, "created_at")?,
        updated_at: row_string(row, "updated_at")?,
    })
}

#[async_trait]
pub trait TutorRepository: Send + Sync {
    async fn insert_tutor_session(&self, input: NewTutorSession) -> Result<TutorSessionRow, StorageError>;
    async fn get_tutor_session(
        &self,
        id: &str,
        user_id: &Option<String>,
    ) -> Result<Option<TutorSessionRow>, StorageError>;
    async fn list_tutor_sessions(
        &self,
        user_id: &Option<String>,
        limit: u32,
    ) -> Result<Vec<TutorSessionRow>, StorageError>;
    async fn save_tutor_session(&self, row: &TutorSessionRow) -> Result<(), StorageError>;
    async fn list_open_tutor_batch(
        &self,
        user_id: &Option<String>,
        limit: u32,
    ) -> Result<Vec<TutorSessionRow>, StorageError>;
    async fn list_ended_tutor_batch(
        &self,
        user_id: &Option<String>,
        limit: u32,
    ) -> Result<Vec<TutorSessionRow>, StorageError>;
    async fn insert_tutor_message(
        &self,
        session_id: &str,
        role: &str,
        content: &str,
        chunk_id: Option<&str>,
        streaming_finished: bool,
    ) -> Result<TutorMessageRow, StorageError>;
    async fn finish_tutor_message(
        &self,
        id: &str,
        content: &str,
        streaming_finished: bool,
    ) -> Result<(), StorageError>;
    async fn list_tutor_messages(&self, session_id: &str) -> Result<Vec<TutorMessageRow>, StorageError>;
    async fn delete_tutor_messages(&self, session_id: &str) -> Result<u64, StorageError>;
    async fn insert_tutor_chunk(
        &self,
        id: &str,
        session_id: &str,
        outline_index: i32,
        provenance: &str,
        text: &str,
        citation_json: &str,
    ) -> Result<TutorChunkRow, StorageError>;
    async fn list_tutor_chunks(&self, session_id: &str) -> Result<Vec<TutorChunkRow>, StorageError>;
    async fn upsert_topic_run(&self, row: &TutorTopicRunRow, user_id: &Option<String>) -> Result<(), StorageError>;
    async fn get_topic_run(
        &self,
        subject_id: &str,
        topic_id: &str,
        user_id: &Option<String>,
    ) -> Result<Option<TutorTopicRunRow>, StorageError>;
    async fn weak_topic_id(
        &self,
        subject_id: &str,
        user_id: &Option<String>,
    ) -> Result<Option<String>, StorageError>;
    async fn tutor_points_today(
        &self,
        topic_id: &str,
        day_start: &str,
        user_id: &Option<String>,
    ) -> Result<i32, StorageError>;
    async fn tutor_stems_today(
        &self,
        topic_id: &str,
        day_start: &str,
        user_id: &Option<String>,
    ) -> Result<Vec<String>, StorageError>;
    async fn set_attempt_tutor_meta(
        &self,
        attempt_id: &str,
        source: &str,
        topic_id: &str,
        run_id: &str,
        covers_chunk_id: &str,
        provenance: &str,
    ) -> Result<(), StorageError>;
}

#[async_trait]
impl TutorRepository for Store {
    async fn insert_tutor_session(&self, input: NewTutorSession) -> Result<TutorSessionRow, StorageError> {
        let id = new_id();
        let now = self.now();
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO tutor_sessions (id, user_id, subject_id, topic_id, run_id, step, last_action_id, last_effects_json, state_json, credit_used, credit_blocked, last_activity_at, ended_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, 0, NULL, '[]', ?6, 0, 0, ?7, NULL, ?8, ?8)",
                [
                    id.clone().into(),
                    opt(&input.user_id),
                    input.subject_id.clone().into(),
                    input.topic_id.clone().into(),
                    input.run_id.clone().into(),
                    input.state_json.into(),
                    input.last_activity_at.clone().into(),
                    now.clone().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        self.get_tutor_session(&id, &input.user_id)
            .await?
            .ok_or(StorageError::Query(sea_orm::DbErr::Custom(
                "tutor session insert vanished".into(),
            )))
    }

    async fn get_tutor_session(
        &self,
        id: &str,
        user_id: &Option<String>,
    ) -> Result<Option<TutorSessionRow>, StorageError> {
        let backend = self.db.get_database_backend();
        let sql = format!(
            "SELECT * FROM tutor_sessions WHERE id = ?1 AND {}",
            user_sql(user_id, "?2")
        );
        let mut values: Vec<Value> = vec![id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        row.map(|r| session_from(&r)).transpose()
    }

    async fn list_tutor_sessions(
        &self,
        user_id: &Option<String>,
        limit: u32,
    ) -> Result<Vec<TutorSessionRow>, StorageError> {
        let backend = self.db.get_database_backend();
        let sql = format!(
            "SELECT * FROM tutor_sessions WHERE {} ORDER BY updated_at DESC LIMIT ?1",
            user_sql(user_id, "?2")
        );
        let mut values: Vec<Value> = vec![(limit as i64).into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        rows.iter().map(session_from).collect()
    }

    async fn save_tutor_session(&self, row: &TutorSessionRow) -> Result<(), StorageError> {
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "UPDATE tutor_sessions SET topic_id = ?2, run_id = ?3, step = ?4, last_action_id = ?5, state_json = ?6, credit_used = ?7, credit_blocked = ?8, last_activity_at = ?9, ended_at = ?10, updated_at = ?11 WHERE id = ?1",
                [
                    row.id.clone().into(),
                    row.topic_id.clone().into(),
                    row.run_id.clone().into(),
                    row.step.into(),
                    opt(&row.last_action_id),
                    row.state_json.clone().into(),
                    row.credit_used.into(),
                    (i32::from(row.credit_blocked)).into(),
                    row.last_activity_at.clone().into(),
                    opt(&row.ended_at),
                    self.now().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    async fn list_open_tutor_batch(
        &self,
        user_id: &Option<String>,
        limit: u32,
    ) -> Result<Vec<TutorSessionRow>, StorageError> {
        let backend = self.db.get_database_backend();
        let sql = format!(
            "SELECT * FROM tutor_sessions WHERE ended_at IS NULL AND {} ORDER BY last_activity_at ASC LIMIT ?1",
            user_sql(user_id, "?2")
        );
        let mut values: Vec<Value> = vec![(limit as i64).into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        rows.iter().map(session_from).collect()
    }

    async fn list_ended_tutor_batch(
        &self,
        user_id: &Option<String>,
        limit: u32,
    ) -> Result<Vec<TutorSessionRow>, StorageError> {
        let backend = self.db.get_database_backend();
        let sql = format!(
            "SELECT * FROM tutor_sessions WHERE ended_at IS NOT NULL AND {} ORDER BY ended_at ASC LIMIT ?1",
            user_sql(user_id, "?2")
        );
        let mut values: Vec<Value> = vec![(limit as i64).into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        rows.iter().map(session_from).collect()
    }

    async fn insert_tutor_message(
        &self,
        session_id: &str,
        role: &str,
        content: &str,
        chunk_id: Option<&str>,
        streaming_finished: bool,
    ) -> Result<TutorMessageRow, StorageError> {
        let id = new_id();
        let created = self.now();
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO tutor_messages (id, session_id, role, content, chunk_id, streaming_finished, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                [
                    id.clone().into(),
                    session_id.into(),
                    role.into(),
                    content.into(),
                    chunk_id.map(|s| s.to_owned()).into(),
                    i32::from(streaming_finished).into(),
                    created.clone().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(TutorMessageRow {
            id,
            session_id: session_id.to_owned(),
            role: role.to_owned(),
            content: content.to_owned(),
            chunk_id: chunk_id.map(|s| s.to_owned()),
            streaming_finished,
            created_at: created,
        })
    }

    async fn finish_tutor_message(
        &self,
        id: &str,
        content: &str,
        streaming_finished: bool,
    ) -> Result<(), StorageError> {
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "UPDATE tutor_messages SET content = ?2, streaming_finished = ?3 WHERE id = ?1",
                [
                    id.into(),
                    content.into(),
                    i32::from(streaming_finished).into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    async fn list_tutor_messages(&self, session_id: &str) -> Result<Vec<TutorMessageRow>, StorageError> {
        let backend = self.db.get_database_backend();
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, session_id, role, content, chunk_id, streaming_finished, created_at FROM tutor_messages WHERE session_id = ?1 ORDER BY created_at ASC",
                [session_id.into()],
            ))
            .await
            .map_err(map_query)?;
        rows.iter()
            .map(|row| {
                let finished: i32 = row
                    .try_get("", "streaming_finished")
                    .map_err(StorageError::Query)?;
                Ok(TutorMessageRow {
                    id: row_string(row, "id")?,
                    session_id: row_string(row, "session_id")?,
                    role: row_string(row, "role")?,
                    content: row_string(row, "content")?,
                    chunk_id: row_opt_string(row, "chunk_id")?,
                    streaming_finished: finished != 0,
                    created_at: row_string(row, "created_at")?,
                })
            })
            .collect()
    }

    async fn delete_tutor_messages(&self, session_id: &str) -> Result<u64, StorageError> {
        let backend = self.db.get_database_backend();
        let result = self
            .db
            .execute(Statement::from_sql_and_values(
                backend,
                "DELETE FROM tutor_messages WHERE session_id = ?1",
                [session_id.into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(result.rows_affected())
    }

    async fn insert_tutor_chunk(
        &self,
        id: &str,
        session_id: &str,
        outline_index: i32,
        provenance: &str,
        text: &str,
        citation_json: &str,
    ) -> Result<TutorChunkRow, StorageError> {
        let created = self.now();
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO tutor_chunks (id, session_id, outline_index, provenance, text, citation_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                [
                    id.into(),
                    session_id.into(),
                    outline_index.into(),
                    provenance.into(),
                    text.into(),
                    citation_json.into(),
                    created.clone().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(TutorChunkRow {
            id: id.to_owned(),
            session_id: session_id.to_owned(),
            outline_index,
            provenance: provenance.to_owned(),
            text: text.to_owned(),
            citation_json: citation_json.to_owned(),
            created_at: created,
        })
    }

    async fn list_tutor_chunks(&self, session_id: &str) -> Result<Vec<TutorChunkRow>, StorageError> {
        let backend = self.db.get_database_backend();
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, session_id, outline_index, provenance, text, citation_json, created_at FROM tutor_chunks WHERE session_id = ?1 ORDER BY created_at ASC",
                [session_id.into()],
            ))
            .await
            .map_err(map_query)?;
        rows.iter()
            .map(|row| {
                Ok(TutorChunkRow {
                    id: row_string(row, "id")?,
                    session_id: row_string(row, "session_id")?,
                    outline_index: row.try_get("", "outline_index").map_err(StorageError::Query)?,
                    provenance: row_string(row, "provenance")?,
                    text: row_string(row, "text")?,
                    citation_json: row_string(row, "citation_json")?,
                    created_at: row_string(row, "created_at")?,
                })
            })
            .collect()
    }

    async fn upsert_topic_run(
        &self,
        row: &TutorTopicRunRow,
        user_id: &Option<String>,
    ) -> Result<(), StorageError> {
        if let Some(existing) = self
            .get_topic_run(&row.subject_id, &row.topic_id, user_id)
            .await?
        {
            let _ = existing;
            let backend = self.db.get_database_backend();
            let sql = format!(
                "UPDATE tutor_topic_runs SET run_id = ?3, needs_review = ?4, learner_state_json = ?5, updated_at = ?6 WHERE subject_id = ?1 AND topic_id = ?2 AND {}",
                user_sql(user_id, "?7")
            );
            let mut values: Vec<Value> = vec![
                row.subject_id.clone().into(),
                row.topic_id.clone().into(),
                row.run_id.clone().into(),
                i32::from(row.needs_review).into(),
                row.learner_state_json.clone().into(),
                self.now().into(),
            ];
            if let Some(uid) = user_id {
                values.push(uid.clone().into());
            }
            self.db
                .execute(Statement::from_sql_and_values(backend, sql, values))
                .await
                .map_err(map_query)?;
            return Ok(());
        }
        let backend = self.db.get_database_backend();
        let now = self.now();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO tutor_topic_runs (id, user_id, subject_id, topic_id, run_id, needs_review, learner_state_json, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                [
                    new_id().into(),
                    opt(user_id),
                    row.subject_id.clone().into(),
                    row.topic_id.clone().into(),
                    row.run_id.clone().into(),
                    i32::from(row.needs_review).into(),
                    row.learner_state_json.clone().into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    async fn get_topic_run(
        &self,
        subject_id: &str,
        topic_id: &str,
        user_id: &Option<String>,
    ) -> Result<Option<TutorTopicRunRow>, StorageError> {
        let backend = self.db.get_database_backend();
        let sql = format!(
            "SELECT subject_id, topic_id, run_id, needs_review, learner_state_json FROM tutor_topic_runs WHERE subject_id = ?1 AND topic_id = ?2 AND {}",
            user_sql(user_id, "?3")
        );
        let mut values: Vec<Value> = vec![subject_id.into(), topic_id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let flag: i32 = row.try_get("", "needs_review").map_err(StorageError::Query)?;
        Ok(Some(TutorTopicRunRow {
            subject_id: row_string(&row, "subject_id")?,
            topic_id: row_string(&row, "topic_id")?,
            run_id: row_string(&row, "run_id")?,
            needs_review: flag != 0,
            learner_state_json: row_string(&row, "learner_state_json")?,
        }))
    }

    async fn weak_topic_id(
        &self,
        subject_id: &str,
        user_id: &Option<String>,
    ) -> Result<Option<String>, StorageError> {
        let backend = self.db.get_database_backend();
        let sql = format!(
            "SELECT topic_id FROM tutor_topic_runs WHERE subject_id = ?1 AND needs_review = 1 AND {} ORDER BY updated_at DESC LIMIT 1",
            user_sql(user_id, "?2")
        );
        let mut values: Vec<Value> = vec![subject_id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        match row {
            Some(row) => Ok(Some(row_string(&row, "topic_id")?)),
            None => Ok(None),
        }
    }

    async fn tutor_points_today(
        &self,
        topic_id: &str,
        day_start: &str,
        user_id: &Option<String>,
    ) -> Result<i32, StorageError> {
        let backend = self.db.get_database_backend();
        let user_bit = match user_id {
            Some(_) => "AND a.user_id = ?3",
            None => "AND a.user_id IS NULL",
        };
        let sql = format!(
            "SELECT COALESCE(SUM(p.amount), 0) AS total FROM points_ledger p JOIN attempts a ON a.id = p.attempt_id WHERE a.source = 'tutor' AND a.topic_id = ?1 AND a.created_at >= ?2 {user_bit}"
        );
        let mut values: Vec<Value> = vec![topic_id.into(), day_start.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        let total: i64 = row
            .and_then(|r| r.try_get::<i64>("", "total").ok())
            .unwrap_or(0);
        Ok(i32::try_from(total).unwrap_or(i32::MAX))
    }

    async fn tutor_stems_today(
        &self,
        topic_id: &str,
        day_start: &str,
        user_id: &Option<String>,
    ) -> Result<Vec<String>, StorageError> {
        let backend = self.db.get_database_backend();
        let user_bit = match user_id {
            Some(_) => "AND a.user_id = ?3",
            None => "AND a.user_id IS NULL",
        };
        let sql = format!(
            "SELECT DISTINCT q.stem AS stem FROM questions q JOIN attempts a ON a.question_id = q.id WHERE a.source = 'tutor' AND a.topic_id = ?1 AND a.created_at >= ?2 {user_bit}"
        );
        let mut values: Vec<Value> = vec![topic_id.into(), day_start.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        rows.iter().map(|row| row_string(row, "stem")).collect()
    }

    async fn set_attempt_tutor_meta(
        &self,
        attempt_id: &str,
        source: &str,
        topic_id: &str,
        run_id: &str,
        covers_chunk_id: &str,
        provenance: &str,
    ) -> Result<(), StorageError> {
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "UPDATE attempts SET source = ?2, topic_id = ?3, run_id = ?4, covers_chunk_id = ?5, provenance = ?6 WHERE id = ?1",
                [
                    attempt_id.into(),
                    source.into(),
                    topic_id.into(),
                    run_id.into(),
                    covers_chunk_id.into(),
                    provenance.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }
}

fn opt(value: &Option<String>) -> Value {
    value.clone().into()
}
