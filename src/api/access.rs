//! Droits d'accès aux projets
//!
//! Toute route qui touche un projet passe par `project_for_user`. Un projet
//! inaccessible répond 404, comme un projet inexistant : la réponse ne révèle
//! pas qu'il existe.

use axum::{http::StatusCode, response::Json};
use sea_orm::*;
use uuid::Uuid;

use crate::db::entities::{org_member, project};

pub type ApiError = (StatusCode, Json<serde_json::Value>);

pub fn api_error(status: StatusCode, message: &str) -> ApiError {
    (status, Json(serde_json::json!({"error": message})))
}

fn db_error(e: DbErr) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Need {
    Read,
    Write,
    /// Supprimer le projet lui-même
    Delete,
}

/// Rôles d'organisation reconnus
pub const ROLES: [&str; 4] = ["owner", "admin", "member", "viewer"];

/// Droits d'un rôle sur les projets de l'organisation. Un rôle inconnu ne
/// donne que la lecture.
fn role_allows(role: &str, need: Need) -> bool {
    match role {
        "owner" | "admin" => true,
        "member" => need != Need::Delete,
        _ => need == Need::Read,
    }
}

/// Rôle de l'utilisateur sur ce projet, ou `None` s'il n'y a pas accès.
/// Un projet personnel n'appartient qu'à son créateur. Un projet
/// d'organisation dépend de l'appartenance actuelle à celle-ci : l'avoir créé
/// ne suffit plus après un départ.
async fn role_on(db: &DatabaseConnection, project: &project::Model, user_id: Uuid) -> Result<Option<String>, DbErr> {
    match project.org_id {
        None => Ok((project.owner_id == user_id).then(|| "owner".to_string())),
        Some(org_id) => Ok(org_member::Entity::find_by_id((org_id, user_id)).one(db).await?.map(|m| m.role)),
    }
}

/// Le slug n'est unique que par propriétaire ou par organisation : on ne
/// cherche que parmi les projets de l'utilisateur, les personnels d'abord.
pub async fn project_for_user(db: &DatabaseConnection, user_id: Uuid, slug: &str, need: Need) -> Result<project::Model, ApiError> {
    let candidates = crate::db::repos::list_projects_for_user(db, user_id).await.map_err(db_error)?;
    let project = candidates
        .into_iter()
        .filter(|p| p.slug == slug)
        .min_by_key(|p| (p.org_id.is_some(), p.created_at))
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Projet non trouvé"))?;

    check(db, project, user_id, need).await
}

/// Même contrôle à partir de l'identifiant du projet (WebSocket)
pub async fn project_by_id_for_user(db: &DatabaseConnection, user_id: Uuid, id: Uuid, need: Need) -> Result<project::Model, ApiError> {
    let project = project::Entity::find_by_id(id)
        .one(db)
        .await
        .map_err(db_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Projet non trouvé"))?;

    check(db, project, user_id, need).await
}

async fn check(db: &DatabaseConnection, project: project::Model, user_id: Uuid, need: Need) -> Result<project::Model, ApiError> {
    match role_on(db, &project, user_id).await.map_err(db_error)? {
        None => Err(api_error(StatusCode::NOT_FOUND, "Projet non trouvé")),
        Some(role) if !role_allows(&role, need) => Err(api_error(StatusCode::FORBIDDEN, "Droits insuffisants")),
        Some(_) => Ok(project),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn droits_par_role() {
        for (role, read, write, delete) in [
            ("owner", true, true, true),
            ("admin", true, true, true),
            ("member", true, true, false),
            ("viewer", true, false, false),
            ("inconnu", true, false, false),
        ] {
            assert_eq!(role_allows(role, Need::Read), read, "{role}");
            assert_eq!(role_allows(role, Need::Write), write, "{role}");
            assert_eq!(role_allows(role, Need::Delete), delete, "{role}");
        }
    }
}
