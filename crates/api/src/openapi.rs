use std::collections::BTreeMap;

use utoipa::OpenApi;

use crate::routes::health::HealthResponse;

/// JSON body of [`crate::error::ApiError`]. `message` is present on invalid and upstream errors.
#[derive(utoipa::ToSchema)]
#[schema(as = ApiError)]
#[allow(dead_code)]
pub struct ApiErrorBody {
    pub error: String,
    pub message: Option<String>,
}

#[derive(utoipa::ToSchema)]
#[schema(as = Subject)]
#[allow(dead_code)]
pub struct SubjectSchema {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
#[schema(as = NewSubject)]
#[allow(dead_code)]
pub struct NewSubjectSchema {
    pub name: String,
    pub description: Option<String>,
}

#[derive(utoipa::ToSchema)]
#[schema(as = Setting)]
#[allow(dead_code)]
pub struct SettingSchema {
    pub id: String,
    pub key: String,
    pub value: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
#[schema(as = NewSetting)]
#[allow(dead_code)]
pub struct NewSettingSchema {
    pub key: String,
    pub value: String,
}

#[derive(utoipa::ToSchema)]
#[schema(as = LocalProfile)]
#[allow(dead_code)]
pub struct LocalProfileSchema {
    pub id: String,
    pub display_name: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(utoipa::ToSchema)]
#[schema(as = NewLocalProfile)]
#[allow(dead_code)]
pub struct NewLocalProfileSchema {
    pub display_name: String,
}

#[derive(utoipa::ToSchema)]
#[schema(as = FlagsResponse)]
#[allow(dead_code)]
pub struct FlagsSchema {
    pub flags: BTreeMap<String, bool>,
}

/// T-001 page envelope. Current list routes still return arrays. Later routes adopt this component.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct Page {
    #[schema(value_type = Vec<Object>)]
    pub items: Vec<serde_json::Value>,
    pub limit: u32,
    pub offset: u32,
    pub has_more: bool,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Self Study AI",
        description = "Local-first study API. Paths and schemas only. No sample tokens.",
        version = "0.1.0"
    ),
    paths(
        crate::routes::health::health,
        crate::routes::openapi::document,
        crate::routes::flags::list,
        crate::routes::subjects::list,
        crate::routes::subjects::create,
        crate::routes::subjects::get_one,
        crate::routes::subjects::update,
        crate::routes::subjects::delete_one,
        crate::routes::settings::list,
        crate::routes::settings::create,
        crate::routes::settings::get_one,
        crate::routes::settings::update,
        crate::routes::settings::delete_one,
        crate::routes::profiles::list,
        crate::routes::profiles::create,
        crate::routes::profiles::get_one,
        crate::routes::profiles::update,
        crate::routes::profiles::delete_one,
    ),
    components(schemas(
        HealthResponse,
        ApiErrorBody,
        SubjectSchema,
        NewSubjectSchema,
        SettingSchema,
        NewSettingSchema,
        LocalProfileSchema,
        NewLocalProfileSchema,
        FlagsSchema,
        Page
    ))
)]
pub struct ApiDoc;

/// Document served by `GET /openapi.json`.
pub fn spec() -> utoipa::openapi::OpenApi {
    let mut doc = ApiDoc::openapi();
    doc.merge(crate::openapi_paths::RemainingApi::openapi());
    doc
}
