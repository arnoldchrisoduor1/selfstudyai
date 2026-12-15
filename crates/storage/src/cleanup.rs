//! One-off data cleanup guarded by install settings.

use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
    Set, TransactionTrait,
};
use std::collections::HashMap;
use study_core::{classify_topic_tree, NewSetting, TopicOutlineRow};

use crate::entities::{
    attempt, card_state, question, review_log, session_question, test_question, topic,
};
use crate::error::{map_query, StorageError};
use crate::repos::SettingRepository;
use crate::Store;

pub const SETTING_CLEANUP_V1_DONE: &str = "cleanup_v1_done";
pub const SETTING_TOPIC_STUDY_FLAGS_V1_DONE: &str = "topic_study_flags_v1_done";

#[derive(Debug, Default, Clone, Copy)]
pub struct CleanupV1Counts {
    pub questions: u64,
    pub attempts: u64,
    pub card_states: u64,
    pub review_logs: u64,
    pub session_questions: u64,
    pub test_questions: u64,
}

fn mock_question_condition() -> Condition {
    Condition::any()
        .add(question::Column::Stem.like("Mock question %"))
        .add(question::Column::GeneratedBy.like("mock%"))
        .add(question::Column::PromptVersion.eq("tutor-template-1"))
}

async fn cleanup_v1_already_done(store: &Store) -> Result<bool, StorageError> {
    let Some(row) = store.find_setting_by_key(SETTING_CLEANUP_V1_DONE).await? else {
        return Ok(false);
    };
    Ok(matches!(row.value.as_str(), "1" | "true"))
}

async fn mark_cleanup_v1_done(store: &Store) -> Result<(), StorageError> {
    let value = "1";
    if let Some(existing) = store.find_setting_by_key(SETTING_CLEANUP_V1_DONE).await? {
        let _ = store
            .update_setting(
                &existing.id,
                NewSetting {
                    key: SETTING_CLEANUP_V1_DONE.to_owned(),
                    value: value.to_owned(),
                },
            )
            .await?;
    } else {
        let _ = store
            .create_setting(NewSetting {
                key: SETTING_CLEANUP_V1_DONE.to_owned(),
                value: value.to_owned(),
            })
            .await?;
    }
    Ok(())
}

impl Store {
    /// Removes legacy mock and tutor-template demo questions once per database.
    pub async fn run_cleanup_v1_if_needed(
        &self,
    ) -> Result<Option<CleanupV1Counts>, StorageError> {
        if cleanup_v1_already_done(self).await? {
            return Ok(None);
        }

        let ids: Vec<String> = question::Entity::find()
            .filter(mock_question_condition())
            .select_only()
            .column(question::Column::Id)
            .into_tuple()
            .all(self.db())
            .await
            .map_err(map_query)?;

        let transaction = self.db().begin().await.map_err(map_query)?;

        let (review_logs, attempts, card_states, session_questions, test_questions, questions) =
            if ids.is_empty() {
                (0, 0, 0, 0, 0, 0)
            } else {
                let review_logs = review_log::Entity::delete_many()
                    .filter(review_log::Column::QuestionId.is_in(ids.clone()))
                    .exec(&transaction)
                    .await
                    .map_err(map_query)?
                    .rows_affected;

                let attempts = attempt::Entity::delete_many()
                    .filter(attempt::Column::QuestionId.is_in(ids.clone()))
                    .exec(&transaction)
                    .await
                    .map_err(map_query)?
                    .rows_affected;

                let card_states = card_state::Entity::delete_many()
                    .filter(card_state::Column::QuestionId.is_in(ids.clone()))
                    .exec(&transaction)
                    .await
                    .map_err(map_query)?
                    .rows_affected;

                let session_questions = session_question::Entity::delete_many()
                    .filter(session_question::Column::QuestionId.is_in(ids.clone()))
                    .exec(&transaction)
                    .await
                    .map_err(map_query)?
                    .rows_affected;

                let test_questions = test_question::Entity::delete_many()
                    .filter(test_question::Column::QuestionId.is_in(ids.clone()))
                    .exec(&transaction)
                    .await
                    .map_err(map_query)?
                    .rows_affected;

                let questions = question::Entity::delete_many()
                    .filter(question::Column::Id.is_in(ids))
                    .exec(&transaction)
                    .await
                    .map_err(map_query)?
                    .rows_affected;

                (
                    review_logs,
                    attempts,
                    card_states,
                    session_questions,
                    test_questions,
                    questions,
                )
            };

        transaction.commit().await.map_err(map_query)?;

        mark_cleanup_v1_done(self).await?;

        Ok(Some(CleanupV1Counts {
            questions,
            attempts,
            card_states,
            review_logs,
            session_questions,
            test_questions,
        }))
    }

    /// Reclassifies existing topics by title rules and drops meta-book questions once.
    pub async fn run_topic_study_flags_v1_if_needed(
        &self,
    ) -> Result<Option<u64>, StorageError> {
        if setting_is_done(self, SETTING_TOPIC_STUDY_FLAGS_V1_DONE).await? {
            return Ok(None);
        }

        let rows = topic::Entity::find()
            .order_by_asc(topic::Column::SourceId)
            .order_by_asc(topic::Column::Position)
            .all(self.db())
            .await
            .map_err(map_query)?;

        let mut by_source: HashMap<String, Vec<topic::Model>> = HashMap::new();
        for row in rows {
            by_source.entry(row.source_id.clone()).or_default().push(row);
        }

        let transaction = self.db().begin().await.map_err(map_query)?;
        let mut updated = 0u64;
        for (_source, mut items) in by_source {
            let id_to_index: HashMap<String, usize> = items
                .iter()
                .enumerate()
                .map(|(index, row)| (row.id.clone(), index))
                .collect();
            let outline: Vec<TopicOutlineRow> = items
                .iter()
                .map(|row| TopicOutlineRow {
                    title: row.title.clone(),
                    parent_index: row
                        .parent_id
                        .as_ref()
                        .and_then(|parent| id_to_index.get(parent).copied()),
                })
                .collect();
            let classified = classify_topic_tree(&outline, None);
            for (model, class) in items.iter_mut().zip(classified.into_iter()) {
                let role = class.role.as_str().to_owned();
                if model.role != role || model.include_in_study != class.include_in_study {
                    let mut active: topic::ActiveModel = model.clone().into();
                    active.role = Set(role);
                    active.include_in_study = Set(class.include_in_study);
                    active.update(&transaction).await.map_err(map_query)?;
                    updated += 1;
                    model.role = class.role.as_str().to_owned();
                    model.include_in_study = class.include_in_study;
                }
            }
        }

        let excluded_topic_ids: Vec<String> = topic::Entity::find()
            .filter(topic::Column::IncludeInStudy.eq(false))
            .select_only()
            .column(topic::Column::Id)
            .into_tuple()
            .all(&transaction)
            .await
            .map_err(map_query)?;

        let meta_condition = meta_book_question_condition();
        let mut delete_ids: Vec<String> = question::Entity::find()
            .filter(meta_condition.clone())
            .select_only()
            .column(question::Column::Id)
            .into_tuple()
            .all(&transaction)
            .await
            .map_err(map_query)?;
        if !excluded_topic_ids.is_empty() {
            let more: Vec<String> = question::Entity::find()
                .filter(question::Column::TopicId.is_in(excluded_topic_ids))
                .select_only()
                .column(question::Column::Id)
                .into_tuple()
                .all(&transaction)
                .await
                .map_err(map_query)?;
            delete_ids.extend(more);
        }
        delete_ids.sort();
        delete_ids.dedup();

        if !delete_ids.is_empty() {
            review_log::Entity::delete_many()
                .filter(review_log::Column::QuestionId.is_in(delete_ids.clone()))
                .exec(&transaction)
                .await
                .map_err(map_query)?;
            attempt::Entity::delete_many()
                .filter(attempt::Column::QuestionId.is_in(delete_ids.clone()))
                .exec(&transaction)
                .await
                .map_err(map_query)?;
            card_state::Entity::delete_many()
                .filter(card_state::Column::QuestionId.is_in(delete_ids.clone()))
                .exec(&transaction)
                .await
                .map_err(map_query)?;
            session_question::Entity::delete_many()
                .filter(session_question::Column::QuestionId.is_in(delete_ids.clone()))
                .exec(&transaction)
                .await
                .map_err(map_query)?;
            test_question::Entity::delete_many()
                .filter(test_question::Column::QuestionId.is_in(delete_ids.clone()))
                .exec(&transaction)
                .await
                .map_err(map_query)?;
            question::Entity::delete_many()
                .filter(question::Column::Id.is_in(delete_ids))
                .exec(&transaction)
                .await
                .map_err(map_query)?;
        }

        transaction.commit().await.map_err(map_query)?;
        mark_setting_done(self, SETTING_TOPIC_STUDY_FLAGS_V1_DONE, "1").await?;
        Ok(Some(updated))
    }
}

async fn setting_is_done(store: &Store, key: &str) -> Result<bool, StorageError> {
    let Some(row) = store.find_setting_by_key(key).await? else {
        return Ok(false);
    };
    Ok(matches!(row.value.as_str(), "1" | "true"))
}

async fn mark_setting_done(store: &Store, key: &str, value: &str) -> Result<(), StorageError> {
    if let Some(existing) = store.find_setting_by_key(key).await? {
        let _ = store
            .update_setting(
                &existing.id,
                NewSetting {
                    key: key.to_owned(),
                    value: value.to_owned(),
                },
            )
            .await?;
    } else {
        let _ = store
            .create_setting(NewSetting {
                key: key.to_owned(),
                value: value.to_owned(),
            })
            .await?;
    }
    Ok(())
}

fn meta_book_question_condition() -> Condition {
    Condition::any()
        .add(question::Column::Stem.like("%ISBN%"))
        .add(question::Column::Stem.like("%isbn%"))
        .add(question::Column::Stem.like("%author of%"))
        .add(question::Column::Stem.like("%Author of%"))
        .add(question::Column::Stem.like("%according to the Preface%"))
        .add(question::Column::Stem.like("%according to the preface%"))
        .add(question::Column::Stem.like("%according to the notes%"))
        .add(question::Column::Stem.like("%according to the passage%"))
}