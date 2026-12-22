//! Device authorization flow for CLI login
//!
//! Flow:
//! 1. CLI calls POST /api/auth/device — gets a device_code + user_code
//! 2. CLI opens browser to /auth/cli?code=<user_code>
//! 3. User logs in and approves
//! 4. App calls POST /api/auth/device/approve with user_code + access token
//! 5. CLI polls GET /api/auth/device/<device_code> until approved
//! 6. CLI receives access_token + refresh_token

use axum::{
    extract::{Extension, Path},
    http::StatusCode,
    response::{IntoResponse, Json},
};
use rand::seq::IndexedRandom;
use sea_orm::{DatabaseConnection, EntityTrait};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

use super::jwt::{create_access_token, create_refresh_token, validate_token, JwtConfig};
use crate::db::entities::user;

/// Durée de vie d'une demande, en secondes
const EXPIRY_SECS: i64 = 300;

/// Nombre maximal de demandes en attente : la route est publique, sans limite
/// elle permettrait de remplir la mémoire du serveur.
const MAX_PENDING: usize = 1000;

/// Consonnes seulement (RFC 8628) : ni mots formés par hasard, ni confusion 0/O ou 1/I
const CODE_ALPHABET: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ";

#[derive(Clone)]
pub struct DeviceStore {
    pub pending: Arc<RwLock<HashMap<String, DeviceRequest>>>,
}

#[derive(Clone, Debug)]
pub struct DeviceRequest {
    pub device_code: String,
    pub user_code: String,
    pub status: DeviceStatus,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub user_email: Option<String>,
    pub user_name: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum DeviceStatus {
    #[serde(rename = "pending")]
    Pending,
    #[serde(rename = "approved")]
    Approved,
    #[serde(rename = "denied")]
    Denied,
}

impl DeviceRequest {
    fn new() -> Self {
        DeviceRequest {
            device_code: Uuid::new_v4().to_string(),
            user_code: generate_user_code(),
            status: DeviceStatus::Pending,
            access_token: None,
            refresh_token: None,
            user_email: None,
            user_name: None,
            created_at: chrono::Utc::now(),
        }
    }

    fn is_expired(&self) -> bool {
        (chrono::Utc::now() - self.created_at).num_seconds() > EXPIRY_SECS
    }
}

/// Jetons et identité remis au CLI une fois la demande approuvée
pub struct Approval {
    pub access_token: String,
    pub refresh_token: String,
    pub user_email: String,
    pub user_name: String,
}

impl DeviceStore {
    pub fn new() -> Self {
        DeviceStore {
            pending: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Crée une demande, ou `None` si trop de demandes sont en attente
    async fn create(&self) -> Option<DeviceRequest> {
        let mut pending = self.pending.write().await;
        pending.retain(|_, r| !r.is_expired());
        if pending.len() >= MAX_PENDING {
            return None;
        }
        let request = DeviceRequest::new();
        pending.insert(request.device_code.clone(), request.clone());
        Some(request)
    }

    /// Applique `change` à la demande en attente qui porte ce code.
    /// Une demande expirée ou déjà traitée n'est plus modifiable.
    async fn resolve(&self, user_code: &str, change: impl FnOnce(&mut DeviceRequest)) -> bool {
        let user_code = user_code.trim().to_uppercase();
        let mut pending = self.pending.write().await;
        let entry = pending
            .values_mut()
            .find(|r| r.user_code == user_code && r.status == DeviceStatus::Pending && !r.is_expired());
        match entry {
            Some(request) => {
                change(request);
                true
            }
            None => false,
        }
    }

    async fn approve(&self, user_code: &str, approval: Approval) -> bool {
        self.resolve(user_code, |r| {
            r.status = DeviceStatus::Approved;
            r.access_token = Some(approval.access_token);
            r.refresh_token = Some(approval.refresh_token);
            r.user_email = Some(approval.user_email);
            r.user_name = Some(approval.user_name);
        })
        .await
    }

    async fn deny(&self, user_code: &str) -> bool {
        self.resolve(user_code, |r| r.status = DeviceStatus::Denied).await
    }

    /// Lit une demande. Une demande traitée ou expirée est retirée : les
    /// jetons ne sont remis qu'une fois.
    async fn poll(&self, device_code: &str) -> Option<DeviceRequest> {
        let mut pending = self.pending.write().await;
        let request = pending.get(device_code)?.clone();
        if request.status != DeviceStatus::Pending || request.is_expired() {
            pending.remove(device_code);
        }
        Some(request)
    }
}

#[derive(Serialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub expires_in: u64,
    pub interval: u64,
}

/// POST /api/auth/device — CLI requests a device code
pub async fn request_device_code(
    Extension(store): Extension<DeviceStore>,
) -> impl IntoResponse {
    let Some(request) = store.create().await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({"error": "Trop de demandes en attente, réessayez plus tard"})),
        )
            .into_response();
    };

    Json(DeviceCodeResponse {
        verification_url: format!("{}/auth/cli?code={}", frontend_url(), request.user_code),
        device_code: request.device_code,
        user_code: request.user_code,
        expires_in: EXPIRY_SECS as u64,
        interval: 2,
    })
    .into_response()
}

/// Adresse du frontend, séparé de l'API. C'est aussi la seule origine que le
/// CORS autorise.
pub fn frontend_url() -> String {
    std::env::var("FRONTEND_URL")
        .ok()
        .map(|url| url.trim().trim_end_matches('/').to_string())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| "http://localhost:3000".to_string())
}

#[derive(Deserialize)]
pub struct ApproveRequest {
    pub user_code: String,
    /// Prouve qui approuve. Le serveur crée lui-même les jetons du CLI.
    pub access_token: String,
}

/// POST /api/auth/device/approve — Web app approves a device code
pub async fn approve_device(
    Extension(store): Extension<DeviceStore>,
    Extension(db): Extension<DatabaseConnection>,
    Json(body): Json<ApproveRequest>,
) -> impl IntoResponse {
    let config = JwtConfig::default();
    let Some(user_id) = access_token_user(&body.access_token, &config) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "Connexion requise pour autoriser le CLI"})),
        )
            .into_response();
    };

    let user = match user::Entity::find_by_id(user_id).one(&db).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "Utilisateur introuvable"})),
            )
                .into_response();
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Base de données indisponible"})),
            )
                .into_response();
        }
    };

    let approval = Approval {
        access_token: create_access_token(user.id, &user.email, &config).unwrap(),
        refresh_token: create_refresh_token(user.id, &user.email, &config).unwrap(),
        user_email: user.email,
        user_name: user.name,
    };

    code_response(store.approve(&body.user_code, approval).await)
}

/// Utilisateur d'un jeton d'accès valide. Un jeton de rafraîchissement est refusé.
fn access_token_user(token: &str, config: &JwtConfig) -> Option<Uuid> {
    let claims = validate_token(token, config).ok()?;
    if claims.token_type != "access" {
        return None;
    }
    Uuid::parse_str(&claims.sub).ok()
}

fn code_response(found: bool) -> axum::response::Response {
    if found {
        Json(serde_json::json!({"ok": true})).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Code invalide ou expiré"})),
        )
            .into_response()
    }
}

#[derive(Deserialize)]
pub struct DenyRequest {
    pub user_code: String,
}

/// POST /api/auth/device/deny — Web app denies a device code
pub async fn deny_device(
    Extension(store): Extension<DeviceStore>,
    Json(body): Json<DenyRequest>,
) -> impl IntoResponse {
    code_response(store.deny(&body.user_code).await)
}

/// GET /api/auth/device/:device_code — CLI polls for approval
pub async fn poll_device(
    Extension(store): Extension<DeviceStore>,
    Path(device_code): Path<String>,
) -> impl IntoResponse {
    let Some(req) = store.poll(&device_code).await else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Device code non trouvé"})),
        )
            .into_response();
    };

    if req.is_expired() {
        return (StatusCode::GONE, Json(serde_json::json!({"status": "expired"}))).into_response();
    }

    match req.status {
        DeviceStatus::Pending => {
            (StatusCode::ACCEPTED, Json(serde_json::json!({"status": "pending"}))).into_response()
        }
        DeviceStatus::Approved => Json(serde_json::json!({
            "status": "approved",
            "access_token": req.access_token,
            "refresh_token": req.refresh_token,
            "user_email": req.user_email,
            "user_name": req.user_name,
        }))
        .into_response(),
        DeviceStatus::Denied => {
            (StatusCode::FORBIDDEN, Json(serde_json::json!({"status": "denied"}))).into_response()
        }
    }
}

/// Code affiché à l'utilisateur, de la forme XXXX-XXXX (environ 34 bits).
/// `rand::rng()` est un générateur cryptographique.
fn generate_user_code() -> String {
    let mut rng = rand::rng();
    let mut group = || -> String {
        (0..4)
            .map(|_| *CODE_ALPHABET.choose(&mut rng).expect("alphabet non vide") as char)
            .collect()
    };
    format!("{}-{}", group(), group())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approval() -> Approval {
        Approval {
            access_token: "a".into(),
            refresh_token: "r".into(),
            user_email: "a@example.test".into(),
            user_name: "A".into(),
        }
    }

    async fn expire(store: &DeviceStore, device_code: &str) {
        store.pending.write().await.get_mut(device_code).unwrap().created_at -=
            chrono::Duration::seconds(EXPIRY_SECS + 1);
    }

    #[test]
    fn code_au_format_attendu_et_non_repete() {
        let codes: std::collections::HashSet<String> = (0..200).map(|_| generate_user_code()).collect();
        assert_eq!(codes.len(), 200);
        for code in codes {
            let (a, b) = code.split_once('-').unwrap();
            assert_eq!((a.len(), b.len()), (4, 4));
            assert!(a.bytes().chain(b.bytes()).all(|c| CODE_ALPHABET.contains(&c)));
        }
    }

    #[tokio::test]
    async fn jetons_remis_une_seule_fois() {
        let store = DeviceStore::new();
        let req = store.create().await.unwrap();
        assert!(store.approve(&req.user_code.to_lowercase(), approval()).await);
        let first = store.poll(&req.device_code).await.unwrap();
        assert_eq!(first.status, DeviceStatus::Approved);
        assert_eq!(first.access_token.as_deref(), Some("a"));
        assert!(store.poll(&req.device_code).await.is_none());
    }

    #[tokio::test]
    async fn demande_traitee_non_modifiable() {
        let store = DeviceStore::new();
        let req = store.create().await.unwrap();
        assert!(store.deny(&req.user_code).await);
        assert!(!store.approve(&req.user_code, approval()).await);
    }

    #[tokio::test]
    async fn demande_expiree_refusee_puis_purgee() {
        let store = DeviceStore::new();
        let req = store.create().await.unwrap();
        expire(&store, &req.device_code).await;
        assert!(!store.approve(&req.user_code, approval()).await);
        store.create().await.unwrap();
        assert!(!store.pending.read().await.contains_key(&req.device_code));
    }

    #[tokio::test]
    async fn nombre_de_demandes_limite() {
        let store = DeviceStore::new();
        for _ in 0..MAX_PENDING {
            assert!(store.create().await.is_some());
        }
        assert!(store.create().await.is_none());
    }

    #[test]
    fn seul_un_jeton_d_acces_valide_permet_d_approuver() {
        let config = |secret: &str| JwtConfig {
            secret: secret.repeat(32),
            access_expiry_hours: 1,
            refresh_expiry_days: 1,
        };
        let (ours, other) = (config("a"), config("b"));
        let id = Uuid::new_v4();
        let access = create_access_token(id, "a@example.test", &ours).unwrap();
        let refresh = create_refresh_token(id, "a@example.test", &ours).unwrap();
        assert_eq!(access_token_user(&access, &ours), Some(id));
        assert_eq!(access_token_user(&access, &other), None);
        assert_eq!(access_token_user(&refresh, &ours), None);
        assert_eq!(access_token_user("", &ours), None);
    }
}
