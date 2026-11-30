use sea_orm::{ConnectionTrait, Statement};
use serde::Serialize;

use crate::error::{map_query, StorageError};
use crate::tenant_user_id;
use crate::Store;

pub const STAGE_NAMES: [&str; 5] = ["upload", "read", "sections", "index", "questions"];

#[derive(Debug, Clone, Serialize)]
pub struct ImportRow {
    pub id: String,
    pub file_name: String,
    pub subject_id: String,
    pub subject_name: String,
    pub status: String,
    pub created_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceStage {
    pub name: String,
    pub status: String,
    pub error: Option<String>,
    pub position: i32,
}

impl Store {
    pub async fn list_imports(&self, limit: u32, offset: u32) -> Result<(Vec<ImportRow>, bool), StorageError> {
        let backend = self.db.get_database_backend();
        let fetch = i64::from(limit) + 1;
        let (sql, values) = match tenant_user_id() {
            None => (
                "SELECT s.id, s.file_name, s.subject_id, COALESCE(sub.name, 'Deleted subject') AS subject_name, s.status, s.created_at, s.deleted_at FROM sources s LEFT JOIN subjects sub ON sub.id = s.subject_id AND sub.deleted_at IS NULL WHERE s.user_id IS NULL ORDER BY s.created_at DESC, s.id ASC LIMIT ?1 OFFSET ?2",
                vec![fetch.into(), i64::from(offset).into()],
            ),
            Some(id) => (
                "SELECT s.id, s.file_name, s.subject_id, COALESCE(sub.name, 'Deleted subject') AS subject_name, s.status, s.created_at, s.deleted_at FROM sources s LEFT JOIN subjects sub ON sub.id = s.subject_id AND sub.deleted_at IS NULL WHERE s.user_id = ?1 ORDER BY s.created_at DESC, s.id ASC LIMIT ?2 OFFSET ?3",
                vec![id.into(), fetch.into(), i64::from(offset).into()],
            ),
        };
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(map_query)?;
        let mut items = Vec::new();
        for row in rows {
            let deleted_at: Option<String> = row.try_get("", "deleted_at").map_err(map_query)?;
            let mut status: String = row.try_get("", "status").map_err(map_query)?;
            if deleted_at.is_some() {
                status = "deleted".into();
            }
            items.push(ImportRow {
                id: row.try_get("", "id").map_err(map_query)?,
                file_name: row.try_get("", "file_name").map_err(map_query)?,
                subject_id: row.try_get("", "subject_id").map_err(map_query)?,
                subject_name: row.try_get("", "subject_name").map_err(map_query)?,
                status,
                created_at: row.try_get("", "created_at").map_err(map_query)?,
                deleted_at,
            });
        }
        let has_more = items.len() > limit as usize;
        items.truncate(limit as usize);
        Ok((items, has_more))
    }

    pub async fn ensure_source_stages(&self, source_id: &str) -> Result<(), StorageError> {
        let now = self.now();
        for (position, name) in STAGE_NAMES.iter().enumerate() {
            self.db
                .execute(Statement::from_sql_and_values(
                    self.db.get_database_backend(),
                    "INSERT OR IGNORE INTO source_stages (source_id, name, status, error, position, updated_at) VALUES (?1, ?2, 'queued', NULL, ?3, ?4)",
                    [
                        source_id.into(),
                        (*name).into(),
                        (position as i32).into(),
                        now.clone().into(),
                    ],
                ))
                .await
                .map_err(map_query)?;
        }
        Ok(())
    }

    pub async fn list_source_stages(&self, source_id: &str) -> Result<Vec<SourceStage>, StorageError> {
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT name, status, error, position FROM source_stages WHERE source_id = ?1 ORDER BY position ASC",
                [source_id.into()],
            ))
            .await
            .map_err(map_query)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(SourceStage {
                name: row.try_get("", "name").map_err(map_query)?,
                status: row.try_get("", "status").map_err(map_query)?,
                error: row.try_get("", "error").map_err(map_query)?,
                position: row.try_get("", "position").map_err(map_query)?,
            });
        }
        Ok(out)
    }

    pub async fn set_source_stage(
        &self,
        source_id: &str,
        name: &str,
        status: &str,
        error: Option<String>,
    ) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE source_stages SET status = ?1, error = ?2, updated_at = ?3 WHERE source_id = ?4 AND name = ?5",
                [
                    status.into(),
                    error.into(),
                    self.now().into(),
                    source_id.into(),
                    name.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn request_source_cancel(&self, source_id: &str) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE sources SET cancel_requested = 1, updated_at = ?2 WHERE id = ?1",
                [source_id.into(), self.now().into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn source_cancel_requested(&self, source_id: &str) -> Result<bool, StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT cancel_requested FROM sources WHERE id = ?1",
                [source_id.into()],
            ))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(false);
        };
        let flag: i64 = row.try_get("", "cancel_requested").map_err(map_query)?;
        Ok(flag != 0)
    }

    pub async fn set_source_options(
        &self,
        source_id: &str,
        generate_questions: bool,
        ocr_requested: bool,
    ) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE sources SET generate_questions = ?2, ocr_requested = ?3 WHERE id = ?1",
                [
                    source_id.into(),
                    i32::from(generate_questions).into(),
                    i32::from(ocr_requested).into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn source_options(&self, source_id: &str) -> Result<(bool, bool), StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT generate_questions, ocr_requested FROM sources WHERE id = ?1",
                [source_id.into()],
            ))
            .await
            .map_err(map_query)?
            .ok_or(StorageError::Invalid("source missing"))?;
        let generate: i64 = row.try_get("", "generate_questions").map_err(map_query)?;
        let ocr: i64 = row.try_get("", "ocr_requested").map_err(map_query)?;
        Ok((generate != 0, ocr != 0))
    }

    pub async fn set_source_file_name(&self, source_id: &str, file_name: &str) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE sources SET file_name = ?2, updated_at = ?3 WHERE id = ?1",
                [source_id.into(), file_name.into(), self.now().into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn clear_source_cancel(&self, source_id: &str) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE sources SET cancel_requested = 0 WHERE id = ?1",
                [source_id.into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn reset_stages_from(&self, source_id: &str, name: &str) -> Result<(), StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT position FROM source_stages WHERE source_id = ?1 AND name = ?2",
                [source_id.into(), name.into()],
            ))
            .await
            .map_err(map_query)?
            .ok_or(StorageError::Invalid("stage missing"))?;
        let position: i32 = row.try_get("", "position").map_err(map_query)?;
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE source_stages SET status = 'queued', error = NULL, updated_at = ?3 WHERE source_id = ?1 AND position >= ?2",
                [source_id.into(), position.into(), self.now().into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn count_review_logs(&self) -> Result<i64, StorageError> {
        let (sql, values) = match tenant_user_id() {
            None => (
                "SELECT COUNT(*) AS n FROM review_logs WHERE deleted_at IS NULL AND user_id IS NULL",
                vec![],
            ),
            Some(id) => (
                "SELECT COUNT(*) AS n FROM review_logs WHERE deleted_at IS NULL AND user_id = ?1",
                vec![id.into()],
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
            .map_err(map_query)?
            .ok_or(StorageError::Invalid("review count missing"))?;
        row.try_get("", "n").map_err(map_query)
    }

    pub async fn review_ratings(&self) -> Result<Vec<String>, StorageError> {
        let (sql, values) = match tenant_user_id() {
            None => (
                "SELECT rating FROM review_logs WHERE deleted_at IS NULL AND user_id IS NULL",
                vec![],
            ),
            Some(id) => (
                "SELECT rating FROM review_logs WHERE deleted_at IS NULL AND user_id = ?1",
                vec![id.into()],
            ),
        };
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
            out.push(row.try_get("", "rating").map_err(map_query)?);
        }
        Ok(out)
    }

    pub async fn open_optimize_job(&self) -> Result<Option<String>, StorageError> {
        let (sql, values) = match tenant_user_id() {
            None => (
                "SELECT id FROM jobs WHERE kind = 'optimize' AND status IN ('queued', 'running') AND user_id IS NULL ORDER BY created_at LIMIT 1",
                vec![],
            ),
            Some(id) => (
                "SELECT id FROM jobs WHERE kind = 'optimize' AND status IN ('queued', 'running') AND user_id = ?1 ORDER BY created_at LIMIT 1",
                vec![id.into()],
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
        match row {
            Some(row) => Ok(Some(row.try_get("", "id").map_err(map_query)?)),
            None => Ok(None),
        }
    }
}
