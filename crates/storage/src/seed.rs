use sea_orm::{ActiveModelTrait, ConnectionTrait, EntityTrait, Set, Statement, TransactionTrait};
use study_core::NewQuestion;

use crate::content_repos::{NewChunkRow, NewTopicRow, TopicRepository};
use crate::entities::{chunk, local_profile, question, source, subject, topic};
use crate::error::{map_query, StorageError};
use crate::sync_meta::new_row_sync_fields;
use crate::Store;

#[derive(Debug, Clone)]
pub struct SeedCounts {
    pub profiles: u32,
    pub subjects: u32,
    pub sources: u32,
    pub questions: u32,
}

impl SeedCounts {
    fn zeros() -> Self {
        Self {
            profiles: 0,
            subjects: 0,
            sources: 0,
            questions: 0,
        }
    }
}

/// One local profile, subject, ready source, topics, chunks, and questions.
/// `questions` are inserted with the given ids after `NewQuestion::normalized`.
#[derive(Debug, Clone)]
pub struct LocalSeed {
    pub profile_id: String,
    pub profile_name: String,
    pub subject_id: String,
    pub subject_name: String,
    pub source_id: String,
    pub source_title: String,
    pub file_name: String,
    pub content_hash: String,
    pub topics: Vec<NewTopicRow>,
    pub chunks: Vec<(String, NewChunkRow)>,
    pub questions: Vec<(String, NewQuestion)>,
}

impl Store {
    pub async fn apply_local_seed(&self, seed: LocalSeed) -> Result<SeedCounts, StorageError> {
        let existing = subject::Entity::find_by_id(&seed.subject_id)
            .one(&self.db)
            .await
            .map_err(map_query)?;
        if existing.is_some() {
            return Ok(SeedCounts::zeros());
        }
        if seed.chunks.is_empty() {
            return Err(StorageError::Invalid("seed pipeline returned zero chunks"));
        }

        let txn = self.db.begin().await.map_err(map_query)?;
        let stamp = self.now();
        let (user_id, version, deleted_at) = new_row_sync_fields();

        local_profile::ActiveModel {
            id: Set(seed.profile_id),
            display_name: Set(seed.profile_name),
            user_id,
            version,
            deleted_at,
            created_at: Set(stamp.clone()),
            updated_at: Set(stamp.clone()),
        }
        .insert(&txn)
        .await
        .map_err(map_query)?;

        let (user_id, version, deleted_at) = new_row_sync_fields();
        subject::ActiveModel {
            id: Set(seed.subject_id.clone()),
            name: Set(seed.subject_name),
            description: Set(None),
            category: Set(None),
            level: Set(None),
            archived: Set(false),
            user_id,
            version,
            deleted_at,
            created_at: Set(stamp.clone()),
            updated_at: Set(stamp.clone()),
        }
        .insert(&txn)
        .await
        .map_err(map_query)?;

        let (user_id, version, deleted_at) = new_row_sync_fields();
        source::ActiveModel {
            id: Set(seed.source_id.clone()),
            subject_id: Set(seed.subject_id.clone()),
            title: Set(seed.source_title),
            kind: Set("notes".into()),
            file_name: Set(seed.file_name),
            content_hash: Set(seed.content_hash),
            status: Set("ready".into()),
            error: Set(None),
            progress: Set(100),
            needs_reembed: Set(true),
            bytes: Set(0),
            page_count: Set(None),
            author: Set(None),
            user_id,
            version,
            deleted_at,
            created_at: Set(stamp.clone()),
            updated_at: Set(stamp.clone()),
        }
        .insert(&txn)
        .await
        .map_err(map_query)?;

        let mut topic_ids = Vec::with_capacity(seed.topics.len());
        for row in &seed.topics {
            let parent_id = row
                .parent_temp_index
                .and_then(|parent| topic_ids.get(parent).cloned());
            let id = study_core::new_id();
            let (user_id, version, deleted_at) = new_row_sync_fields();
            topic::ActiveModel {
                id: Set(id.clone()),
                source_id: Set(seed.source_id.clone()),
                parent_id: Set(parent_id),
                title: Set(row.title.clone()),
                position: Set(row.position),
                is_core: Set(row.is_core),
                role: Set(row.role.as_str().to_owned()),
                include_in_study: Set(row.include_in_study),
                user_id,
                version,
                deleted_at,
                created_at: Set(stamp.clone()),
                updated_at: Set(stamp.clone()),
            }
            .insert(&txn)
            .await
            .map_err(map_query)?;
            topic_ids.push(id);
        }

        let backend = self.db.get_database_backend();
        for (id, row) in &seed.chunks {
            let topic_id = topic_ids
                .get(row.topic_temp_index)
                .cloned()
                .ok_or(StorageError::Invalid("chunk topic index invalid"))?;
            let (user_id, version, deleted_at) = new_row_sync_fields();
            chunk::ActiveModel {
                id: Set(id.clone()),
                source_id: Set(seed.source_id.clone()),
                topic_id: Set(topic_id.clone()),
                position: Set(row.position),
                text: Set(row.text.clone()),
                token_count: Set(row.token_count),
                page_ref: Set(row.page_ref.clone()),
                user_id,
                version,
                deleted_at,
                created_at: Set(stamp.clone()),
                updated_at: Set(stamp.clone()),
            }
            .insert(&txn)
            .await
            .map_err(map_query)?;
            txn.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chunks_fts (chunk_id, source_id, topic_id, text) VALUES (?, ?, ?, ?)",
                [
                    id.clone().into(),
                    seed.source_id.clone().into(),
                    topic_id.into(),
                    row.text.clone().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        }

        let question_count = seed.questions.len() as u32;
        for (id, input) in seed.questions {
            let input = input.normalized().map_err(StorageError::Invalid)?;
            let options = input
                .options
                .as_ref()
                .map(|value| serde_json::to_string(value).unwrap_or_else(|_| "null".into()));
            let citations = serde_json::to_string(&input.citations)
                .map_err(|_| StorageError::Invalid("citations serialize failed"))?;
            let (user_id, version, deleted_at) = new_row_sync_fields();
            question::ActiveModel {
                id: Set(id),
                subject_id: Set(input.subject_id),
                source_id: Set(input.source_id),
                topic_id: Set(input.topic_id),
                kind: Set(input.kind),
                cognitive_level: Set(input.cognitive_level),
                stem: Set(input.stem),
                options: Set(options),
                correct_option: Set(input.correct_option),
                model_answer: Set(input.model_answer),
                explanation: Set(input.explanation),
                grounding: Set(input.grounding),
                citations: Set(citations),
                is_gold: Set(input.is_gold),
                gold_status: Set(input.gold_status),
                status: Set(input.status),
                generated_by: Set(input.generated_by),
                prompt_version: Set(input.prompt_version),
                user_id,
                version,
                deleted_at,
                created_at: Set(stamp.clone()),
            }
            .insert(&txn)
            .await
            .map_err(map_query)?;
        }

        txn.commit().await.map_err(map_query)?;
        Ok(SeedCounts {
            profiles: 1,
            subjects: 1,
            sources: 1,
            questions: question_count,
        })
    }

    /// Insert one topic and its chunks when that title is missing on the source.
    /// Returns true when a topic was created.
    pub async fn ensure_named_topic(
        &self,
        source_id: &str,
        title: &str,
        passages: &[String],
    ) -> Result<bool, StorageError> {
        if passages.is_empty() {
            return Err(StorageError::Invalid("topic needs a passage"));
        }
        let existing = self.list_topics(source_id, false).await?;
        if existing.iter().any(|topic| topic.title == title) {
            return Ok(false);
        }
        let position = existing.len() as i32;
        let txn = self.db.begin().await.map_err(map_query)?;
        let stamp = self.now();
        let topic_id = study_core::new_id();
        let (user_id, version, deleted_at) = new_row_sync_fields();
        topic::ActiveModel {
            id: Set(topic_id.clone()),
            source_id: Set(source_id.to_owned()),
            parent_id: Set(None),
            title: Set(title.to_owned()),
            position: Set(position),
            is_core: Set(true),
            role: Set(study_core::TopicRole::Core.as_str().to_owned()),
            include_in_study: Set(true),
            user_id,
            version,
            deleted_at,
            created_at: Set(stamp.clone()),
            updated_at: Set(stamp.clone()),
        }
        .insert(&txn)
        .await
        .map_err(map_query)?;

        let backend = self.db.get_database_backend();
        for (position, text) in passages.iter().enumerate() {
            let id = study_core::new_id();
            let (user_id, version, deleted_at) = new_row_sync_fields();
            chunk::ActiveModel {
                id: Set(id.clone()),
                source_id: Set(source_id.to_owned()),
                topic_id: Set(topic_id.clone()),
                position: Set(position as i32),
                text: Set(text.clone()),
                token_count: Set(text.split_whitespace().count() as i32),
                page_ref: Set(None),
                user_id,
                version,
                deleted_at,
                created_at: Set(stamp.clone()),
                updated_at: Set(stamp.clone()),
            }
            .insert(&txn)
            .await
            .map_err(map_query)?;
            txn.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO chunks_fts (chunk_id, source_id, topic_id, text) VALUES (?, ?, ?, ?)",
                [
                    id.into(),
                    source_id.to_owned().into(),
                    topic_id.clone().into(),
                    text.clone().into(),
                ],
            ))
            .await
            .map_err(map_query)?;
        }
        txn.commit().await.map_err(map_query)?;
        Ok(true)
    }
}
