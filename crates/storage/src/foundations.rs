use sea_orm::{ConnectionTrait, Statement};
use study_core::new_id;

use crate::error::{map_query, StorageError};
use crate::tenant::tenant_user_id;
use crate::Store;

pub enum IdempotencyClaim {
    Started,
    Replay { status_code: i64, response_body: String },
    HashConflict,
}

impl Store {
    pub async fn begin_idempotency(
        &self,
        scope: &str,
        key: &str,
        request_hash: &str,
    ) -> Result<IdempotencyClaim, StorageError> {
        let now = self.now();
        let inserted = self
            .db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"INSERT INTO idempotency_keys
                   (id, scope, idempotency_key, request_hash, status_code, response_body, created_at, updated_at)
                   VALUES (?1, ?2, ?3, ?4, 0, '', ?5, ?5)"#,
                [
                    new_id().into(),
                    scope.into(),
                    key.into(),
                    request_hash.into(),
                    now.into(),
                ],
            ))
            .await;
        match inserted {
            Ok(_) => Ok(IdempotencyClaim::Started),
            Err(err) => {
                let text = err.to_string();
                if text.contains("UNIQUE") || text.contains("unique") {
                    self.read_claim(scope, key, request_hash).await
                } else {
                    Err(StorageError::Query(err))
                }
            }
        }
    }

    async fn read_claim(
        &self,
        scope: &str,
        key: &str,
        request_hash: &str,
    ) -> Result<IdempotencyClaim, StorageError> {
        for _ in 0..20 {
            let Some(row) = self.load_idempotency(scope, key).await? else {
                return Err(StorageError::Query(sea_orm::DbErr::Custom(
                    "idempotency row missing after conflict".into(),
                )));
            };
            let (hash, status, body) = row;
            if hash != request_hash {
                return Ok(IdempotencyClaim::HashConflict);
            }
            if status != 0 {
                return Ok(IdempotencyClaim::Replay {
                    status_code: status,
                    response_body: body,
                });
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        Ok(IdempotencyClaim::HashConflict)
    }

    async fn load_idempotency(
        &self,
        scope: &str,
        key: &str,
    ) -> Result<Option<(String, i64, String)>, StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT request_hash, status_code, response_body FROM idempotency_keys WHERE scope = ?1 AND idempotency_key = ?2",
                [scope.into(), key.into()],
            ))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let hash: String = row.try_get("", "request_hash").map_err(map_query)?;
        let status: i64 = row.try_get("", "status_code").map_err(map_query)?;
        let body: String = row.try_get("", "response_body").map_err(map_query)?;
        Ok(Some((hash, status, body)))
    }

    pub async fn finish_idempotency(
        &self,
        scope: &str,
        key: &str,
        status_code: i64,
        response_body: &str,
    ) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE idempotency_keys SET status_code = ?1, response_body = ?2, updated_at = ?3 WHERE scope = ?4 AND idempotency_key = ?5",
                [
                    status_code.into(),
                    response_body.into(),
                    self.now().into(),
                    scope.into(),
                    key.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub fn idempotency_scope() -> String {
        match tenant_user_id() {
            Some(id) => format!("user:{id}"),
            None => "local".to_owned(),
        }
    }

    pub async fn flag_enabled(&self, name: &str) -> Result<bool, StorageError> {
        if let Some(user_id) = tenant_user_id() {
            if let Some(enabled) = self.override_enabled(&user_id, name).await? {
                return Ok(enabled);
            }
        }
        self.install_enabled(name).await
    }

    pub async fn resolved_flags(&self, names: &[&str]) -> Result<Vec<(String, bool)>, StorageError> {
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            out.push(((*name).to_owned(), self.flag_enabled(name).await?));
        }
        Ok(out)
    }

    pub async fn set_install_flag(&self, name: &str, enabled: bool) -> Result<(), StorageError> {
        let updated = self
            .db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "UPDATE feature_flags SET enabled = ?1, updated_at = ?2 WHERE name = ?3",
                [i32::from(enabled).into(), self.now().into(), name.into()],
            ))
            .await
            .map_err(map_query)?;
        if updated.rows_affected() == 0 {
            return Err(StorageError::Invalid("unknown feature flag"));
        }
        Ok(())
    }

    pub async fn set_flag_override(
        &self,
        user_id: &str,
        name: &str,
        enabled: bool,
    ) -> Result<(), StorageError> {
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"INSERT INTO feature_flag_overrides (user_id, name, enabled, updated_at)
                   VALUES (?1, ?2, ?3, ?4)
                   ON CONFLICT (user_id, name) DO UPDATE SET
                     enabled = excluded.enabled,
                     updated_at = excluded.updated_at"#,
                [
                    user_id.into(),
                    name.into(),
                    i32::from(enabled).into(),
                    self.now().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    async fn install_enabled(&self, name: &str) -> Result<bool, StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT enabled FROM feature_flags WHERE name = ?1",
                [name.into()],
            ))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(false);
        };
        let enabled: i32 = row.try_get("", "enabled").map_err(map_query)?;
        Ok(enabled != 0)
    }

    async fn override_enabled(&self, user_id: &str, name: &str) -> Result<Option<bool>, StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT enabled FROM feature_flag_overrides WHERE user_id = ?1 AND name = ?2",
                [user_id.into(), name.into()],
            ))
            .await
            .map_err(map_query)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let enabled: i32 = row.try_get("", "enabled").map_err(map_query)?;
        Ok(Some(enabled != 0))
    }
}

#[cfg(test)]
mod tests {
    use sea_orm::{ConnectionTrait, DatabaseBackend, Statement};

    use crate::connect;
    use crate::migrator::Migrator;
    use sea_orm_migration::MigratorTrait;

    #[tokio::test]
    async fn down_drops_foundations_tables() {
        let store = connect("sqlite::memory:").await.expect("db");
        for _ in 0..8 {
            let audit = store
                .db
                .query_one(Statement::from_sql_and_values(
                    DatabaseBackend::Sqlite,
                    "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'audit_log'",
                    [],
                ))
                .await
                .expect("query");
            if audit.is_none() {
                break;
            }
            Migrator::down(store.db(), Some(1)).await.expect("down");
        }
        for name in ["idempotency_keys", "feature_flags", "feature_flag_overrides", "jobs", "audit_log", "outbox"] {
            let row = store
                .db
                .query_one(Statement::from_sql_and_values(
                    DatabaseBackend::Sqlite,
                    "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [name.into()],
                ))
                .await
                .expect("query");
            assert!(row.is_none(), "{name} still present");
        }
    }
}
