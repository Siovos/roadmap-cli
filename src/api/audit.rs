//! Audit log API endpoint

use axum::{extract::{Extension, Path, Query}, http::StatusCode, response::{IntoResponse, Json}};
use sea_orm::DatabaseConnection;
use serde::Deserialize;
use crate::auth::middleware::AuthUser;
use super::access::{project_for_user, Need};

#[derive(Deserialize)]
pub struct AuditParams { pub limit: Option<u64> }

pub async fn get_activity(Extension(db): Extension<DatabaseConnection>, Extension(user): Extension<AuthUser>, Path(slug): Path<String>, Query(params): Query<AuditParams>) -> impl IntoResponse {
    let project = match project_for_user(&db, user.id, &slug, Need::Read).await { Ok(p) => p, Err(e) => return e.into_response() };
    match crate::db::repos::get_activity(&db, project.id, params.limit.unwrap_or(50)).await {
        Ok(logs) => Json(serde_json::to_value(&logs).unwrap()).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))).into_response(),
    }
}
