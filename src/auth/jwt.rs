//! JWT token generation and validation

use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,        // user_id
    pub email: String,
    pub exp: usize,         // expiration timestamp
    pub iat: usize,         // issued at
    pub token_type: String, // "access" or "refresh"
}

pub struct JwtConfig {
    pub secret: String,
    pub access_expiry_hours: i64,
    pub refresh_expiry_days: i64,
}

/// Longueur minimale du secret, en octets (HS256 : 256 bits)
const MIN_SECRET_LEN: usize = 32;

fn check_secret(secret: Option<String>) -> Result<String, String> {
    match secret {
        None => Err("JWT_SECRET n'est pas défini".to_string()),
        Some(s) if s.trim().len() < MIN_SECRET_LEN => Err(format!(
            "JWT_SECRET est trop court (min {} caractères)",
            MIN_SECRET_LEN
        )),
        Some(s) => Ok(s),
    }
}

/// Lit JWT_SECRET. Il n'y a volontairement aucune valeur par défaut : le code
/// est public, un secret connu permettrait de forger des jetons.
pub fn secret_from_env() -> Result<String, String> {
    check_secret(std::env::var("JWT_SECRET").ok())
}

impl Default for JwtConfig {
    fn default() -> Self {
        JwtConfig {
            secret: secret_from_env().expect("JWT_SECRET est vérifié au démarrage du serveur"),
            access_expiry_hours: 1,
            refresh_expiry_days: 30,
        }
    }
}

pub fn create_access_token(user_id: Uuid, email: &str, config: &JwtConfig) -> Result<String, String> {
    let now = Utc::now();
    let exp = now + Duration::hours(config.access_expiry_hours);

    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        exp: exp.timestamp() as usize,
        iat: now.timestamp() as usize,
        token_type: "access".to_string(),
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(config.secret.as_bytes()),
    )
    .map_err(|e| format!("Erreur JWT: {}", e))
}

pub fn create_refresh_token(user_id: Uuid, email: &str, config: &JwtConfig) -> Result<String, String> {
    let now = Utc::now();
    let exp = now + Duration::days(config.refresh_expiry_days);

    let claims = Claims {
        sub: user_id.to_string(),
        email: email.to_string(),
        exp: exp.timestamp() as usize,
        iat: now.timestamp() as usize,
        token_type: "refresh".to_string(),
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(config.secret.as_bytes()),
    )
    .map_err(|e| format!("Erreur JWT: {}", e))
}

pub fn validate_token(token: &str, config: &JwtConfig) -> Result<Claims, String> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| format!("Token invalide: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_absent_refuse() {
        assert!(check_secret(None).is_err());
    }

    #[test]
    fn secret_vide_ou_trop_court_refuse() {
        assert!(check_secret(Some(String::new())).is_err());
        assert!(check_secret(Some(" ".repeat(40))).is_err());
        // Anciennes valeurs par défaut, publiées dans le dépôt
        assert!(check_secret(Some("roadmap-dev-secret-change-me".into())).is_err());
        assert!(check_secret(Some("change-me-in-production".into())).is_err());
    }

    #[test]
    fn secret_assez_long_accepte() {
        let secret = "a".repeat(MIN_SECRET_LEN);
        assert_eq!(check_secret(Some(secret.clone())), Ok(secret));
    }
}
