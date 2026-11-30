use sea_orm::{ConnectionTrait, Statement};
use study_core::new_id;

use crate::error::{map_query, StorageError};
use crate::Store;

impl Store {
    pub async fn insert_audit(
        &self,
        user_id: Option<String>,
        action: &str,
        target_id: Option<String>,
        ip: Option<String>,
        user_agent: Option<String>,
    ) -> Result<(), StorageError> {
        let now = self.now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"INSERT INTO audit_log
                   (id, user_id, action, target_id, ip, user_agent, created_at, updated_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)"#,
                [
                    new_id().into(),
                    user_id.into(),
                    action.into(),
                    target_id.into(),
                    ip.into(),
                    user_agent.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn list_audit(&self) -> Result<Vec<(String, Option<String>, Option<String>)>, StorageError> {
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT action, user_id, ip FROM audit_log ORDER BY created_at",
                [],
            ))
            .await
            .map_err(map_query)?;
        rows.iter()
            .map(|row| {
                Ok((
                    row.try_get("", "action").map_err(map_query)?,
                    row.try_get("", "user_id").map_err(map_query)?,
                    row.try_get("", "ip").map_err(map_query)?,
                ))
            })
            .collect()
    }
}
