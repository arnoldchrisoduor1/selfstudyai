use sea_orm::{ConnectionTrait, Statement};

use crate::error::{map_query, StorageError};
use crate::tenant_user_id;
use crate::Store;

fn mode_user() -> String {
    tenant_user_id().unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct InferenceModeRow {
    pub user_id: String,
    pub mode: String,
    pub provider_id: Option<String>,
    pub updated_at: String,
}

impl Store {
    pub async fn get_inference_mode(&self) -> Result<Option<InferenceModeRow>, StorageError> {
        let user = mode_user();
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT user_id, mode, provider_id, updated_at FROM inference_mode WHERE user_id = ?1",
                [user.into()],
            ))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(InferenceModeRow {
            user_id: row.try_get("", "user_id").map_err(map_query)?,
            mode: row.try_get("", "mode").map_err(map_query)?,
            provider_id: row.try_get("", "provider_id").map_err(map_query)?,
            updated_at: row.try_get("", "updated_at").map_err(map_query)?,
        }))
    }

    pub async fn set_inference_mode(
        &self,
        mode: &str,
        provider_id: Option<&str>,
    ) -> Result<InferenceModeRow, StorageError> {
        let user = mode_user();
        let stamp = self.now();
        let backend = self.db.get_database_backend();
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "DELETE FROM inference_mode WHERE user_id = ?1",
                [user.clone().into()],
            ))
            .await
            .map_err(map_query)?;
        self.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO inference_mode (user_id, mode, provider_id, updated_at) VALUES (?1, ?2, ?3, ?4)",
                [
                    user.clone().into(),
                    mode.into(),
                    provider_id.map(str::to_owned).into(),
                    stamp.clone().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(InferenceModeRow {
            user_id: user,
            mode: mode.to_owned(),
            provider_id: provider_id.map(str::to_owned),
            updated_at: stamp,
        })
    }

    pub async fn set_test_title_format(
        &self,
        test_id: &str,
        title: Option<&str>,
        format: &str,
    ) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE tests SET title = ?1, format = ?2 WHERE id = ?3",
                [
                    title.map(str::to_owned).into(),
                    format.into(),
                    test_id.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn test_title_format(
        &self,
        test_id: &str,
    ) -> Result<(Option<String>, String), StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT title, format FROM tests WHERE id = ?1",
                [test_id.into()],
            ))
            .await
            .map_err(map_query)?
            .ok_or(StorageError::Invalid("missing final test"))?;
        let format: String = row.try_get("", "format").map_err(map_query)?;
        Ok((row.try_get("", "title").map_err(map_query)?, format))
    }

    pub async fn list_test_title_format(&self) -> Result<Vec<(String, Option<String>, String)>, StorageError> {
        let clause = match tenant_user_id() {
            None => "user_id IS NULL",
            Some(_) => "user_id = ?1",
        };
        let values = match tenant_user_id() {
            None => Vec::new(),
            Some(id) => vec![id.into()],
        };
        let sql = format!("SELECT id, title, format FROM tests WHERE deleted_at IS NULL AND {clause}");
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
                row.try_get("", "title").map_err(map_query)?,
                row.try_get("", "format").map_err(map_query)?,
            ));
        }
        Ok(out)
    }
}
