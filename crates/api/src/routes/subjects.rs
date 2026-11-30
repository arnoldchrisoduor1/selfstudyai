use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use storage::SubjectRepository;
use study_core::NewSubject;

use crate::error::ApiError;
use crate::flags;
use crate::learning_services::due_queue;
use crate::state::AppState;
use crate::tenant_scope::with_data_tenant;

#[derive(Debug, Deserialize)]
pub struct SubjectListQuery {
    pub include_archived: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/subjects",
    operation_id = "subjects_list",
    responses(
        (status = 200, description = "JSON array. This route does not use the Page envelope.", body = [crate::openapi::SubjectSchema]),
        (status = 400, description = "Invalid request", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SubjectListQuery>,
) -> Result<Json<Vec<Value>>, ApiError> {
    with_data_tenant(&state, &headers, || async {
        let taxonomy = flags::enabled(&state, "subject_taxonomy").await;
        let review = flags::enabled(&state, "review_load").await;
        let mut rows = state.store.list_subjects().await?;
        if taxonomy && !query.include_archived.unwrap_or(false) {
            rows.retain(|row| !row.archived);
        }
        let due = if review {
            due_counts(&state).await?
        } else {
            std::collections::HashMap::new()
        };
        let mut projected: Vec<Value> = rows
            .into_iter()
            .map(|row| project_subject(row, taxonomy, review, &due))
            .collect();
        for item in &mut projected {
            if let Some(id) = item.get("id").and_then(|value| value.as_str()).map(str::to_owned) {
                crate::phase3::decorate_subject(&state, item, &id).await?;
            }
        }
        Ok(Json(projected))
    })
    .await
}

#[utoipa::path(
    get,
    path = "/subjects/{id}",
    operation_id = "subjects_get",
    params(("id" = String, Path, description = "Subject id")),
    responses(
        (status = 200, description = "Subject", body = crate::openapi::SubjectSchema),
        (status = 404, description = "Missing subject", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn get_one(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    with_data_tenant(&state, &headers, || async {
        let taxonomy = flags::enabled(&state, "subject_taxonomy").await;
        let review = flags::enabled(&state, "review_load").await;
        let due = if review {
            due_counts(&state).await?
        } else {
            std::collections::HashMap::new()
        };
        let Some(row) = state.store.get_subject(&id).await? else {
            return Err(ApiError::NotFound);
        };
        let mut projected = project_subject(row, taxonomy, review, &due);
        crate::phase3::decorate_subject(&state, &mut projected, &id).await?;
        Ok(Json(projected))
    })
    .await
}

#[utoipa::path(
    post,
    path = "/subjects",
    operation_id = "subjects_create",
    request_body = crate::openapi::NewSubjectSchema,
    responses(
        (status = 201, description = "Created", body = crate::openapi::SubjectSchema),
        (status = 400, description = "Invalid subject", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<NewSubject>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    with_data_tenant(&state, &headers, || async {
        let taxonomy = flags::enabled(&state, "subject_taxonomy").await;
        let mut body = body;
        if !taxonomy {
            body.category = None;
            body.level = None;
            body.archived = false;
        }
        let body = body.normalized().map_err(ApiError::Invalid)?;
        let created = state.store.create_subject(body).await?;
        Ok((
            StatusCode::CREATED,
            Json(project_subject(
                created,
                taxonomy,
                false,
                &std::collections::HashMap::new(),
            )),
        ))
    })
    .await
}

#[utoipa::path(
    patch,
    path = "/subjects/{id}",
    operation_id = "subjects_update",
    params(("id" = String, Path, description = "Subject id")),
    request_body = crate::openapi::NewSubjectSchema,
    responses(
        (status = 200, description = "Updated", body = crate::openapi::SubjectSchema),
        (status = 400, description = "Invalid subject", body = crate::openapi::ApiErrorBody),
        (status = 404, description = "Missing subject", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(value): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    with_data_tenant(&state, &headers, || async {
        let taxonomy = flags::enabled(&state, "subject_taxonomy").await;
        let Some(existing) = state.store.get_subject(&id).await? else {
            return Err(ApiError::NotFound);
        };
        let name = value
            .get("name")
            .and_then(|item| item.as_str())
            .unwrap_or(existing.name.as_str())
            .to_owned();
        let description = if value.get("description").is_some() {
            value
                .get("description")
                .and_then(|item| item.as_str())
                .map(ToOwned::to_owned)
        } else {
            existing.description.clone()
        };
        let mut category = existing.category.clone();
        let mut level = existing.level.clone();
        let mut archived = existing.archived;
        if taxonomy {
            if value.get("category").is_some() {
                category = match value.get("category") {
                    Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(text.clone()),
                    _ => return Err(ApiError::Invalid("label must be 1..=64 characters")),
                };
            }
            if value.get("level").is_some() {
                level = match value.get("level") {
                    Some(Value::Null) => None,
                    Some(Value::String(text)) => Some(text.clone()),
                    _ => return Err(ApiError::Invalid("label must be 1..=64 characters")),
                };
            }
            if let Some(flag) = value.get("archived").and_then(|item| item.as_bool()) {
                archived = flag;
            }
        }
        let input = NewSubject {
            name,
            description,
            category,
            level,
            archived,
        }
        .normalized()
        .map_err(ApiError::Invalid)?;
        let updated = state
            .store
            .update_subject(&id, input)
            .await?
            .ok_or(ApiError::NotFound)?;
        crate::phase3::apply_exam_on(&state, &id, &value).await?;
        let mut projected = project_subject(updated, taxonomy, false, &std::collections::HashMap::new());
        crate::phase3::decorate_subject(&state, &mut projected, &id).await?;
        Ok(Json(projected))
    })
    .await
}

fn project_subject(
    subject: study_core::Subject,
    taxonomy: bool,
    review: bool,
    due: &std::collections::HashMap<String, i64>,
) -> Value {
    let mut value = serde_json::to_value(&subject).unwrap_or_else(|_| json!({}));
    if let Some(object) = value.as_object_mut() {
        if !taxonomy {
            object.remove("category");
            object.remove("level");
            object.remove("archived");
        }
        if review {
            object.insert(
                "due_count".into(),
                json!(due.get(&subject.id).copied().unwrap_or(0)),
            );
        }
    }
    value
}

async fn due_counts(
    state: &AppState,
) -> Result<std::collections::HashMap<String, i64>, ApiError> {
    use storage::QuestionRepository;
    let mut counts = std::collections::HashMap::new();
    for item in due_queue(state, None).await? {
        let Some(question) = state.store.get_question(&item.question_id).await? else {
            continue;
        };
        *counts.entry(question.subject_id).or_insert(0) += 1;
    }
    Ok(counts)
}

#[utoipa::path(
    delete,
    path = "/subjects/{id}",
    operation_id = "subjects_delete",
    params(("id" = String, Path, description = "Subject id")),
    responses(
        (status = 204, description = "Deleted"),
        (status = 404, description = "Missing subject", body = crate::openapi::ApiErrorBody)
    )
)]
pub async fn delete_one(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    with_data_tenant(&state, &headers, || async {
        if state.store.delete_subject(&id).await? {
            Ok(StatusCode::NO_CONTENT)
        } else {
            Err(ApiError::NotFound)
        }
    })
    .await
}
