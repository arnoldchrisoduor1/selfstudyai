use serde::{Deserialize, Serialize};

/// Background job row returned by `GET /jobs/{id}`. `user_id` stays in storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub progress: i32,
    pub error: Option<String>,
    pub resource_table: Option<String>,
    pub resource_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}
