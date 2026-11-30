use sea_orm::{ConnectionTrait, Statement};
use study_core::{new_id, Job};

use crate::error::{map_query, StorageError};
use crate::Store;

pub struct StoredJob {
    pub user_id: Option<String>,
    pub job: Job,
}

impl Store {
    pub async fn insert_job(
        &self,
        user_id: Option<String>,
        kind: &str,
        resource_table: &str,
        resource_id: &str,
    ) -> Result<Job, StorageError> {
        let id = new_id();
        let now = self.now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"INSERT INTO jobs
                   (id, user_id, kind, status, progress, error, resource_table, resource_id, created_at, updated_at, finished_at)
                   VALUES (?1, ?2, ?3, 'queued', 0, NULL, ?4, ?5, ?6, ?6, NULL)"#,
                [
                    id.clone().into(),
                    user_id.into(),
                    kind.into(),
                    resource_table.into(),
                    resource_id.into(),
                    now.clone().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(Job {
            id,
            kind: kind.to_owned(),
            status: "queued".into(),
            progress: 0,
            error: None,
            resource_table: Some(resource_table.to_owned()),
            resource_id: Some(resource_id.to_owned()),
            created_at: now.clone(),
            updated_at: now,
            finished_at: None,
        })
    }

    pub async fn update_job(
        &self,
        id: &str,
        status: &str,
        progress: i32,
        error: Option<String>,
        finished: bool,
    ) -> Result<(), StorageError> {
        let now = self.now();
        self.db
            .execute(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"UPDATE jobs
                   SET status = ?1, progress = ?2, error = ?3, updated_at = ?4,
                       finished_at = CASE WHEN ?5 = 1 THEN ?4 ELSE finished_at END
                   WHERE id = ?6"#,
                [
                    status.into(),
                    progress.clamp(0, 100).into(),
                    error.into(),
                    now.into(),
                    i32::from(finished).into(),
                    id.into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        Ok(())
    }

    pub async fn get_job(&self, id: &str) -> Result<Option<StoredJob>, StorageError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"SELECT id, user_id, kind, status, progress, error, resource_table, resource_id,
                          created_at, updated_at, finished_at
                   FROM jobs WHERE id = ?1"#,
                [id.into()],
            ))
            .await
            .map_err(map_query)?;
        row.map(|row| stored_job(&row)).transpose()
    }

    pub async fn jobs_for_resource(
        &self,
        resource_table: &str,
        resource_id: &str,
    ) -> Result<Vec<StoredJob>, StorageError> {
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                r#"SELECT id, user_id, kind, status, progress, error, resource_table, resource_id,
                          created_at, updated_at, finished_at
                   FROM jobs WHERE resource_table = ?1 AND resource_id = ?2
                   ORDER BY created_at"#,
                [resource_table.into(), resource_id.into()],
            ))
            .await
            .map_err(map_query)?;
        rows.iter().map(stored_job).collect()
    }
}

fn stored_job(row: &sea_orm::QueryResult) -> Result<StoredJob, StorageError> {
    let progress: i32 = row.try_get("", "progress").map_err(map_query)?;
    Ok(StoredJob {
        user_id: row.try_get("", "user_id").map_err(map_query)?,
        job: Job {
            id: row.try_get("", "id").map_err(map_query)?,
            kind: row.try_get("", "kind").map_err(map_query)?,
            status: row.try_get("", "status").map_err(map_query)?,
            progress,
            error: row.try_get("", "error").map_err(map_query)?,
            resource_table: row.try_get("", "resource_table").map_err(map_query)?,
            resource_id: row.try_get("", "resource_id").map_err(map_query)?,
            created_at: row.try_get("", "created_at").map_err(map_query)?,
            updated_at: row.try_get("", "updated_at").map_err(map_query)?,
            finished_at: row.try_get("", "finished_at").map_err(map_query)?,
        },
    })
}
