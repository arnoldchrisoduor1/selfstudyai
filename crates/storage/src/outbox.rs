use sea_orm::{ConnectionTrait, Statement};
use study_core::new_id;

use crate::error::{map_query, StorageError};
use crate::Store;

#[derive(Debug, Clone)]
pub struct OutboxRow {
    pub event_type: String,
    pub payload: String,
    pub delivered_at: Option<String>,
    pub user_id: Option<String>,
}

impl Store {
    pub async fn insert_outbox(
        &self,
        user_id: Option<String>,
        event_type: &str,
        payload: &str,
    ) -> Result<String, StorageError> {
        let id = new_id();
        let now = self.now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"INSERT INTO outbox (id, user_id, event_type, payload, created_at, delivered_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, NULL)"#,
                [
                    id.clone().into(),
                    user_id.into(),
                    event_type.into(),
                    payload.into(),
                    now.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(id)
    }

    pub async fn mark_outbox_delivered(&self, id: &str) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE outbox SET delivered_at = ?1 WHERE id = ?2 AND delivered_at IS NULL",
                [self.now().into(), id.into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn sweep_outbox(&self) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE outbox SET delivered_at = ?1 WHERE delivered_at IS NULL",
                [self.now().into()],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn list_outbox(&self) -> Result<Vec<OutboxRow>, StorageError> {
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT event_type, payload, delivered_at, user_id FROM outbox ORDER BY created_at",
                [],
            ))
            .await
            .map_err(map_query)?;
        rows.iter()
            .map(|row| {
                Ok(OutboxRow {
                    event_type: row.try_get("", "event_type").map_err(map_query)?,
                    payload: row.try_get("", "payload").map_err(map_query)?,
                    delivered_at: row.try_get("", "delivered_at").map_err(map_query)?,
                    user_id: row.try_get("", "user_id").map_err(map_query)?,
                })
            })
            .collect()
    }
}
