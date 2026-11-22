//! Shared API types: bearer-token authentication, guards and JSON errors.

use cot::StatusCode;
use cot::auth::db::DatabaseUser;
use cot::db::query;
use cot::http::header::AUTHORIZATION;
use cot::json::Json;
use cot::request::extractors::FromRequestHead;
use cot::request::{RequestExt, RequestHead};
use cot::response::{IntoResponse, Response};
use serde::Serialize;

use crate::models::{ApiToken, Role, UserProfile};

/// The authenticated person, as seen by the rest of the application.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub role: Role,
}

impl CurrentUser {
    #[must_use]
    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }

    #[must_use]
    pub fn view(&self) -> UserView {
        UserView {
            id: self.user_id,
            username: self.username.clone(),
            display_name: self.display_name.clone(),
            role: self.role.as_str(),
            is_admin: self.is_admin(),
            active: true,
        }
    }
}

/// Public representation of an account.
#[derive(Debug, Clone, Serialize)]
pub struct UserView {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: &'static str,
    pub is_admin: bool,
    pub active: bool,
}

/// JSON body used for every error response.
#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
}

/// An error that can be turned into a JSON response.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    #[must_use]
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    #[must_use]
    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "Token ausente, inválido o perteneciente a una cuenta desactivada.",
        )
    }

    #[must_use]
    pub fn forbidden() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "Esta operación requiere el rol administrador.",
        )
    }

    #[must_use]
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    #[must_use]
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }

    /// Convert the error into a JSON HTTP response.
    ///
    /// # Errors
    ///
    /// Returns an error if the response cannot be built.
    pub fn into_response(self) -> cot::Result<Response> {
        Json(ErrorBody {
            error: self.message,
        })
        .with_status(self.status)
        .into_response()
    }
}

/// Authentication data extracted from the `Authorization: Bearer <token>` header.
#[derive(Debug, Clone)]
pub struct ApiSession {
    pub user: Option<CurrentUser>,
    pub token_hash: Option<String>,
}

impl ApiSession {
    const fn anonymous() -> Self {
        Self {
            user: None,
            token_hash: None,
        }
    }
}

impl FromRequestHead for ApiSession {
    async fn from_request_head(head: &RequestHead) -> cot::Result<Self> {
        let Some(token) = bearer_token(head) else {
            return Ok(Self::anonymous());
        };
        let token_hash = hash_token(token);
        let lookup_hash = token_hash.clone();
        let db = head.context().database();

        let Some(api_token) = query!(ApiToken, $token_hash == lookup_hash).get(db).await? else {
            return Ok(Self::anonymous());
        };
        let user_id = api_token.user_id;
        let Some(user) = DatabaseUser::get_by_id(db, user_id).await? else {
            return Ok(Self::anonymous());
        };

        let profile = query!(UserProfile, $user_id == user_id).get(db).await?;
        let (display_name, role, active) = match profile {
            Some(profile) => {
                let role = profile.role();
                (profile.display_name, role, profile.active)
            }
            None => (user.username().to_owned(), Role::User, true),
        };
        if !active {
            return Ok(Self::anonymous());
        }

        Ok(Self {
            user: Some(CurrentUser {
                user_id: user.id(),
                username: user.username().to_owned(),
                display_name,
                role,
            }),
            token_hash: Some(token_hash),
        })
    }
}

#[inline(never)]
fn bearer_token(head: &RequestHead) -> Option<&str> {
    bearer_token_value(head.headers.get(AUTHORIZATION)?.to_str().ok()?)
}

#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn bearer_token_value(value: &str) -> Option<&str> {
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?;
    if token.bytes().all(|byte| byte == b' ' || byte == b'\t') {
        None
    } else {
        Some(token)
    }
}

/// Generate a 256-bit opaque token.
#[must_use]
pub fn generate_token() -> String {
    hex::encode(rand::random::<[u8; 32]>())
}

/// Hash a token before persisting or looking it up.
#[must_use]
pub fn hash_token(token: &str) -> String {
    hex::encode(blake3::hash(token.as_bytes()).as_bytes())
}

/// Require a valid bearer token.
///
/// # Errors
///
/// Returns an unauthorized error when the session is anonymous.
pub fn require_user(session: &ApiSession) -> Result<CurrentUser, ApiError> {
    session.user.clone().ok_or_else(ApiError::unauthorized)
}

/// Require a valid bearer token owned by an administrator.
///
/// # Errors
///
/// Returns an unauthorized error when anonymous, or a forbidden error when the
/// account does not have the `admin` role.
pub fn require_admin(session: &ApiSession) -> Result<CurrentUser, ApiError> {
    let user = require_user(session)?;
    if user.is_admin() {
        Ok(user)
    } else {
        Err(ApiError::forbidden())
    }
}

#[cfg(test)]
mod tests {
    use super::{bearer_token_value, generate_token, hash_token};

    #[test]
    fn generated_token_is_256_bits_of_hex() {
        let token = generate_token();
        assert_eq!(token.len(), 64);
        assert!(token.chars().all(|character| character.is_ascii_hexdigit()));
    }

    #[test]
    fn hashing_is_stable_and_hex_encoded() {
        assert_eq!(hash_token("same-token"), hash_token("same-token"));
        assert_ne!(hash_token("same-token"), hash_token("other-token"));
        assert_eq!(hash_token("same-token").len(), 64);
    }

    #[test]
    fn bearer_header_parsing() {
        assert_eq!(bearer_token_value("Bearer abc123"), Some("abc123"));
        assert_eq!(bearer_token_value("bearer abc123"), Some("abc123"));
        assert_eq!(bearer_token_value("Basic abc123"), None);
        assert_eq!(bearer_token_value("Bearer   "), None);
        assert_eq!(bearer_token_value(""), None);
    }
}
