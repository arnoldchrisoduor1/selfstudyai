//! Tutor lessons, learning events, journals, learner goals, saved questions, and seen-question memory. Raw SQL.

use async_trait::async_trait;
use sea_orm::{ConnectionTrait, QueryResult, Statement, Value};
use study_core::new_id;

use crate::error::{map_query, StorageError};
use crate::Store;

#[derive(Debug, Clone)]
pub struct NewLearningEvent {
    pub user_id: Option<String>,
    pub subject_id: String,
    pub topic_id: Option<String>,
    pub concept: String,
    pub detail: Option<String>,
    pub source: String,
    pub outcome: String,
    pub question_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LearningEventRow {
    pub id: String,
    pub subject_id: String,
    pub topic_id: Option<String>,
    pub concept: String,
    pub detail: Option<String>,
    pub source: String,
    pub outcome: String,
    pub question_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewJournalEntry {
    pub user_id: Option<String>,
    pub session_id: String,
    pub subject_id: String,
    pub topic_id: String,
    pub felt: String,
    pub improve: String,
    pub direction: String,
}

#[derive(Debug, Clone)]
pub struct JournalRow {
    pub id: String,
    pub session_id: String,
    pub subject_id: String,
    pub topic_id: String,
    pub felt: String,
    pub improve: String,
    pub direction: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewLearnerGoal {
    pub user_id: Option<String>,
    pub scope: String,
    pub subject_id: Option<String>,
    pub topic_id: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct LearnerGoalRow {
    pub id: String,
    pub scope: String,
    pub subject_id: Option<String>,
    pub topic_id: Option<String>,
    pub text: String,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewSavedQuestion {
    pub user_id: Option<String>,
    pub question_id: String,
    pub subject_id: String,
    pub session_id: Option<String>,
    pub user_answer: Option<String>,
    pub correct: Option<bool>,
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SavedQuestionRow {
    pub id: String,
    pub question_id: String,
    pub subject_id: String,
    pub session_id: Option<String>,
    pub user_answer: Option<String>,
    pub correct: Option<bool>,
    pub note: Option<String>,
    pub created_at: String,
}

#[async_trait]
pub trait ExperienceRepository: Send + Sync {
    async fn get_tutor_lesson(
        &self,
        topic_id: &str,
        section_key: &str,
        prompt_version: &str,
    ) -> Result<Option<String>, StorageError>;
    async fn put_tutor_lesson(
        &self,
        topic_id: &str,
        section_key: &str,
        prompt_version: &str,
        title: &str,
        body_json: &str,
    ) -> Result<(), StorageError>;

    async fn insert_learning_event(&self, input: NewLearningEvent) -> Result<(), StorageError>;
    async fn list_learning_events(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
        topic_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<LearningEventRow>, StorageError>;

    async fn insert_journal_entry(&self, input: NewJournalEntry) -> Result<JournalRow, StorageError>;
    async fn list_journal_entries(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
        topic_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<JournalRow>, StorageError>;

    async fn insert_learner_goal(&self, input: NewLearnerGoal) -> Result<LearnerGoalRow, StorageError>;
    async fn list_learner_goals(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
        topic_id: Option<&str>,
        only_active: bool,
    ) -> Result<Vec<LearnerGoalRow>, StorageError>;
    async fn get_learner_goal(
        &self,
        user_id: &Option<String>,
        id: &str,
    ) -> Result<Option<LearnerGoalRow>, StorageError>;
    async fn update_learner_goal(
        &self,
        user_id: &Option<String>,
        id: &str,
        text: Option<&str>,
        active: Option<bool>,
    ) -> Result<Option<LearnerGoalRow>, StorageError>;
    async fn delete_learner_goal(&self, user_id: &Option<String>, id: &str) -> Result<bool, StorageError>;

    async fn upsert_saved_question(&self, input: NewSavedQuestion) -> Result<SavedQuestionRow, StorageError>;
    async fn list_saved_questions(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
    ) -> Result<Vec<SavedQuestionRow>, StorageError>;
    async fn get_saved_question(
        &self,
        user_id: &Option<String>,
        id: &str,
    ) -> Result<Option<SavedQuestionRow>, StorageError>;
    async fn get_saved_by_question(
        &self,
        user_id: &Option<String>,
        question_id: &str,
    ) -> Result<Option<SavedQuestionRow>, StorageError>;
    async fn update_saved_note(
        &self,
        user_id: &Option<String>,
        id: &str,
        note: &str,
    ) -> Result<Option<SavedQuestionRow>, StorageError>;
    async fn delete_saved_question(&self, user_id: &Option<String>, id: &str) -> Result<bool, StorageError>;

    async fn record_seen_hashes(
        &self,
        user_id: &Option<String>,
        subject_id: &str,
        topic_id: Option<&str>,
        hashes: &[String],
    ) -> Result<(), StorageError>;
    async fn list_seen_hashes(
        &self,
        user_id: &Option<String>,
        subject_id: &str,
    ) -> Result<Vec<String>, StorageError>;
}

fn user_sql(user_id: &Option<String>, n: usize) -> String {
    match user_id {
        Some(_) => format!("user_id = ?{n}"),
        None => "user_id IS NULL".to_owned(),
    }
}

fn opt(value: &Option<String>) -> Value {
    value.clone().into()
}

fn s(row: &QueryResult, name: &str) -> Result<String, StorageError> {
    row.try_get("", name).map_err(StorageError::Query)
}

fn so(row: &QueryResult, name: &str) -> Result<Option<String>, StorageError> {
    row.try_get("", name).map_err(StorageError::Query)
}

fn goal_from(row: &QueryResult) -> Result<LearnerGoalRow, StorageError> {
    let active: i32 = row.try_get("", "active").map_err(StorageError::Query)?;
    Ok(LearnerGoalRow {
        id: s(row, "id")?,
        scope: s(row, "scope")?,
        subject_id: so(row, "subject_id")?,
        topic_id: so(row, "topic_id")?,
        text: s(row, "text")?,
        active: active != 0,
        created_at: s(row, "created_at")?,
    })
}

fn saved_from(row: &QueryResult) -> Result<SavedQuestionRow, StorageError> {
    let correct: Option<i32> = row.try_get("", "correct").map_err(StorageError::Query)?;
    Ok(SavedQuestionRow {
        id: s(row, "id")?,
        question_id: s(row, "question_id")?,
        subject_id: s(row, "subject_id")?,
        session_id: so(row, "session_id")?,
        user_answer: so(row, "user_answer")?,
        correct: correct.map(|v| v != 0),
        note: so(row, "note")?,
        created_at: s(row, "created_at")?,
    })
}

fn journal_from(row: &QueryResult) -> Result<JournalRow, StorageError> {
    Ok(JournalRow {
        id: s(row, "id")?,
        session_id: s(row, "session_id")?,
        subject_id: s(row, "subject_id")?,
        topic_id: s(row, "topic_id")?,
        felt: s(row, "felt")?,
        improve: s(row, "improve")?,
        direction: s(row, "direction")?,
        created_at: s(row, "created_at")?,
    })
}

fn event_from(row: &QueryResult) -> Result<LearningEventRow, StorageError> {
    Ok(LearningEventRow {
        id: s(row, "id")?,
        subject_id: s(row, "subject_id")?,
        topic_id: so(row, "topic_id")?,
        concept: s(row, "concept")?,
        detail: so(row, "detail")?,
        source: s(row, "source")?,
        outcome: s(row, "outcome")?,
        question_id: so(row, "question_id")?,
        created_at: s(row, "created_at")?,
    })
}

impl Store {
    async fn exec(&self, sql: &str, values: Vec<Value>) -> Result<u64, StorageError> {
        let backend = self.db.get_database_backend();
        let res = self
            .db
            .execute(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        Ok(res.rows_affected())
    }

    async fn rows(&self, sql: &str, values: Vec<Value>) -> Result<Vec<QueryResult>, StorageError> {
        let backend = self.db.get_database_backend();
        self.db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)
    }
}

#[async_trait]
impl ExperienceRepository for Store {
    async fn get_tutor_lesson(
        &self,
        topic_id: &str,
        section_key: &str,
        prompt_version: &str,
    ) -> Result<Option<String>, StorageError> {
        let rows = self
            .rows(
                "SELECT body_json FROM tutor_lessons WHERE topic_id = ?1 AND section_key = ?2 AND prompt_version = ?3 LIMIT 1",
                vec![topic_id.into(), section_key.into(), prompt_version.into()],
            )
            .await?;
        rows.first().map(|r| s(r, "body_json")).transpose()
    }

    async fn put_tutor_lesson(
        &self,
        topic_id: &str,
        section_key: &str,
        prompt_version: &str,
        title: &str,
        body_json: &str,
    ) -> Result<(), StorageError> {
        self.exec(
            "DELETE FROM tutor_lessons WHERE topic_id = ?1 AND section_key = ?2 AND prompt_version = ?3",
            vec![topic_id.into(), section_key.into(), prompt_version.into()],
        )
        .await?;
        self.exec(
            "INSERT INTO tutor_lessons (id, topic_id, section_key, prompt_version, title, body_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            vec![
                new_id().into(),
                topic_id.into(),
                section_key.into(),
                prompt_version.into(),
                title.into(),
                body_json.into(),
                self.now().into(),
            ],
        )
        .await?;
        Ok(())
    }

    async fn insert_learning_event(&self, input: NewLearningEvent) -> Result<(), StorageError> {
        self.exec(
            "INSERT INTO learning_events (id, user_id, subject_id, topic_id, concept, detail, source, outcome, question_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            vec![
                new_id().into(),
                opt(&input.user_id),
                input.subject_id.into(),
                opt(&input.topic_id),
                input.concept.into(),
                opt(&input.detail),
                input.source.into(),
                input.outcome.into(),
                opt(&input.question_id),
                self.now().into(),
            ],
        )
        .await?;
        Ok(())
    }

    async fn list_learning_events(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
        topic_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<LearningEventRow>, StorageError> {
        let mut values: Vec<Value> = Vec::new();
        let mut clauses = vec![user_sql(user_id, 1)];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        if let Some(subject) = subject_id {
            values.push(subject.into());
            clauses.push(format!("subject_id = ?{}", values.len()));
        }
        if let Some(topic) = topic_id {
            values.push(topic.into());
            clauses.push(format!("topic_id = ?{}", values.len()));
        }
        values.push((limit as i64).into());
        let sql = format!(
            "SELECT * FROM learning_events WHERE {} ORDER BY created_at DESC, id DESC LIMIT ?{}",
            clauses.join(" AND "),
            values.len()
        );
        self.rows(&sql, values).await?.iter().map(event_from).collect()
    }

    async fn insert_journal_entry(&self, input: NewJournalEntry) -> Result<JournalRow, StorageError> {
        let id = new_id();
        self.exec(
            "INSERT INTO lesson_journal (id, user_id, session_id, subject_id, topic_id, felt, improve, direction, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            vec![
                id.clone().into(),
                opt(&input.user_id),
                input.session_id.clone().into(),
                input.subject_id.clone().into(),
                input.topic_id.clone().into(),
                input.felt.clone().into(),
                input.improve.clone().into(),
                input.direction.clone().into(),
                self.now().into(),
            ],
        )
        .await?;
        let rows = self
            .rows("SELECT * FROM lesson_journal WHERE id = ?1", vec![id.into()])
            .await?;
        rows.first()
            .map(journal_from)
            .transpose()?
            .ok_or(StorageError::Query(sea_orm::DbErr::Custom("journal insert vanished".into())))
    }

    async fn list_journal_entries(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
        topic_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<JournalRow>, StorageError> {
        let mut values: Vec<Value> = Vec::new();
        let mut clauses = vec![user_sql(user_id, 1)];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        if let Some(subject) = subject_id {
            values.push(subject.into());
            clauses.push(format!("subject_id = ?{}", values.len()));
        }
        if let Some(topic) = topic_id {
            values.push(topic.into());
            clauses.push(format!("topic_id = ?{}", values.len()));
        }
        values.push((limit as i64).into());
        let sql = format!(
            "SELECT * FROM lesson_journal WHERE {} ORDER BY created_at DESC, id DESC LIMIT ?{}",
            clauses.join(" AND "),
            values.len()
        );
        self.rows(&sql, values).await?.iter().map(journal_from).collect()
    }

    async fn insert_learner_goal(&self, input: NewLearnerGoal) -> Result<LearnerGoalRow, StorageError> {
        let id = new_id();
        self.exec(
            "INSERT INTO learner_goals (id, user_id, scope, subject_id, topic_id, text, active, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
            vec![
                id.clone().into(),
                opt(&input.user_id),
                input.scope.into(),
                opt(&input.subject_id),
                opt(&input.topic_id),
                input.text.into(),
                self.now().into(),
            ],
        )
        .await?;
        self.get_learner_goal(&input.user_id, &id)
            .await?
            .ok_or(StorageError::Query(sea_orm::DbErr::Custom("goal insert vanished".into())))
    }

    async fn list_learner_goals(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
        topic_id: Option<&str>,
        only_active: bool,
    ) -> Result<Vec<LearnerGoalRow>, StorageError> {
        let mut values: Vec<Value> = Vec::new();
        let mut clauses = vec![user_sql(user_id, 1)];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        // A subject or topic filter also returns account goals and the matching broader scopes.
        if subject_id.is_some() || topic_id.is_some() {
            let mut scope_parts = vec!["scope = 'account'".to_owned()];
            if let Some(subject) = subject_id {
                values.push(subject.into());
                scope_parts.push(format!("(scope = 'subject' AND subject_id = ?{})", values.len()));
            }
            if let Some(topic) = topic_id {
                values.push(topic.into());
                scope_parts.push(format!("(scope = 'topic' AND topic_id = ?{})", values.len()));
            }
            clauses.push(format!("({})", scope_parts.join(" OR ")));
        }
        if only_active {
            clauses.push("active = 1".to_owned());
        }
        let sql = format!(
            "SELECT * FROM learner_goals WHERE {} ORDER BY created_at DESC, id DESC",
            clauses.join(" AND ")
        );
        self.rows(&sql, values).await?.iter().map(goal_from).collect()
    }

    async fn get_learner_goal(
        &self,
        user_id: &Option<String>,
        id: &str,
    ) -> Result<Option<LearnerGoalRow>, StorageError> {
        let mut values: Vec<Value> = vec![id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let sql = format!("SELECT * FROM learner_goals WHERE id = ?1 AND {}", user_sql(user_id, 2));
        self.rows(&sql, values).await?.first().map(goal_from).transpose()
    }

    async fn update_learner_goal(
        &self,
        user_id: &Option<String>,
        id: &str,
        text: Option<&str>,
        active: Option<bool>,
    ) -> Result<Option<LearnerGoalRow>, StorageError> {
        let Some(current) = self.get_learner_goal(user_id, id).await? else {
            return Ok(None);
        };
        let next_text = text.map(str::to_owned).unwrap_or(current.text);
        let next_active = active.unwrap_or(current.active);
        self.exec(
            "UPDATE learner_goals SET text = ?2, active = ?3 WHERE id = ?1",
            vec![id.into(), next_text.into(), i32::from(next_active).into()],
        )
        .await?;
        self.get_learner_goal(user_id, id).await
    }

    async fn delete_learner_goal(&self, user_id: &Option<String>, id: &str) -> Result<bool, StorageError> {
        let mut values: Vec<Value> = vec![id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let sql = format!("DELETE FROM learner_goals WHERE id = ?1 AND {}", user_sql(user_id, 2));
        Ok(self.exec(&sql, values).await? > 0)
    }

    async fn upsert_saved_question(&self, input: NewSavedQuestion) -> Result<SavedQuestionRow, StorageError> {
        if let Some(existing) = self.get_saved_by_question(&input.user_id, &input.question_id).await? {
            self.exec(
                "UPDATE saved_questions SET user_answer = COALESCE(?2, user_answer), correct = COALESCE(?3, correct), note = COALESCE(?4, note) WHERE id = ?1",
                vec![
                    existing.id.clone().into(),
                    opt(&input.user_answer),
                    input.correct.map(|v| i32::from(v)).into(),
                    opt(&input.note),
                ],
            )
            .await?;
            return self
                .get_saved_question(&input.user_id, &existing.id)
                .await?
                .ok_or(StorageError::Query(sea_orm::DbErr::Custom("saved update vanished".into())));
        }
        let id = new_id();
        self.exec(
            "INSERT INTO saved_questions (id, user_id, question_id, subject_id, session_id, user_answer, correct, note, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            vec![
                id.clone().into(),
                opt(&input.user_id),
                input.question_id.clone().into(),
                input.subject_id.clone().into(),
                opt(&input.session_id),
                opt(&input.user_answer),
                input.correct.map(|v| i32::from(v)).into(),
                opt(&input.note),
                self.now().into(),
            ],
        )
        .await?;
        self.get_saved_question(&input.user_id, &id)
            .await?
            .ok_or(StorageError::Query(sea_orm::DbErr::Custom("saved insert vanished".into())))
    }

    async fn list_saved_questions(
        &self,
        user_id: &Option<String>,
        subject_id: Option<&str>,
    ) -> Result<Vec<SavedQuestionRow>, StorageError> {
        let mut values: Vec<Value> = Vec::new();
        let mut clauses = vec![user_sql(user_id, 1)];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        if let Some(subject) = subject_id {
            values.push(subject.into());
            clauses.push(format!("subject_id = ?{}", values.len()));
        }
        let sql = format!(
            "SELECT * FROM saved_questions WHERE {} ORDER BY created_at DESC, id DESC",
            clauses.join(" AND ")
        );
        self.rows(&sql, values).await?.iter().map(saved_from).collect()
    }

    async fn get_saved_question(
        &self,
        user_id: &Option<String>,
        id: &str,
    ) -> Result<Option<SavedQuestionRow>, StorageError> {
        let mut values: Vec<Value> = vec![id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let sql = format!("SELECT * FROM saved_questions WHERE id = ?1 AND {}", user_sql(user_id, 2));
        self.rows(&sql, values).await?.first().map(saved_from).transpose()
    }

    async fn get_saved_by_question(
        &self,
        user_id: &Option<String>,
        question_id: &str,
    ) -> Result<Option<SavedQuestionRow>, StorageError> {
        let mut values: Vec<Value> = vec![question_id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let sql = format!(
            "SELECT * FROM saved_questions WHERE question_id = ?1 AND {}",
            user_sql(user_id, 2)
        );
        self.rows(&sql, values).await?.first().map(saved_from).transpose()
    }

    async fn update_saved_note(
        &self,
        user_id: &Option<String>,
        id: &str,
        note: &str,
    ) -> Result<Option<SavedQuestionRow>, StorageError> {
        if self.get_saved_question(user_id, id).await?.is_none() {
            return Ok(None);
        }
        self.exec(
            "UPDATE saved_questions SET note = ?2 WHERE id = ?1",
            vec![id.into(), note.into()],
        )
        .await?;
        self.get_saved_question(user_id, id).await
    }

    async fn delete_saved_question(&self, user_id: &Option<String>, id: &str) -> Result<bool, StorageError> {
        let mut values: Vec<Value> = vec![id.into()];
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        let sql = format!("DELETE FROM saved_questions WHERE id = ?1 AND {}", user_sql(user_id, 2));
        Ok(self.exec(&sql, values).await? > 0)
    }

    async fn record_seen_hashes(
        &self,
        user_id: &Option<String>,
        subject_id: &str,
        topic_id: Option<&str>,
        hashes: &[String],
    ) -> Result<(), StorageError> {
        for hash in hashes {
            self.exec(
                "INSERT INTO seen_questions (id, user_id, subject_id, topic_id, hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                vec![
                    new_id().into(),
                    opt(user_id),
                    subject_id.into(),
                    topic_id.map(str::to_owned).into(),
                    hash.clone().into(),
                    self.now().into(),
                ],
            )
            .await?;
        }
        Ok(())
    }

    async fn list_seen_hashes(
        &self,
        user_id: &Option<String>,
        subject_id: &str,
    ) -> Result<Vec<String>, StorageError> {
        let mut values: Vec<Value> = Vec::new();
        if let Some(uid) = user_id {
            values.push(uid.clone().into());
        }
        values.push(subject_id.into());
        let sql = format!(
            "SELECT DISTINCT hash FROM seen_questions WHERE {} AND subject_id = ?{}",
            user_sql(user_id, 1),
            values.len()
        );
        self.rows(&sql, values).await?.iter().map(|r| s(r, "hash")).collect()
    }
}
