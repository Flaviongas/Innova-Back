//! Registration, login, logout and current-account endpoints.

use chrono::Utc;
use cot::StatusCode;
use cot::auth::db::{DatabaseUser, DatabaseUserCredentials};
use cot::common_types::Password;
use cot::db::{Auto, Database, Model, query};
use cot::json::Json;
use cot::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiSession, UserView, generate_token, hash_token, require_user};
use crate::models::{ApiToken, ROLE_USER, Role, UserProfile};

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub display_name: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub token_type: &'static str,
    pub user: UserView,
}

#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn validate_username(username: &str) -> Result<(), &'static str> {
    let length = username.chars().count();
    if !(3..=50).contains(&length) {
        return Err("El nombre de usuario debe tener entre 3 y 50 caracteres.");
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(
            "El nombre de usuario solo puede usar letras, números, punto, guion y guion bajo.",
        );
    }
    Ok(())
}

#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn validate_display_name(display_name: &str) -> Result<(), &'static str> {
    let length = display_name.chars().count();
    if !(2..=100).contains(&length) {
        return Err("El nombre para mostrar debe tener entre 2 y 100 caracteres.");
    }
    Ok(())
}

#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn validate_password(password: &str) -> Result<(), &'static str> {
    let length = password.chars().count();
    if !(8..=128).contains(&length) {
        return Err("La contraseña debe tener entre 8 y 128 caracteres.");
    }
    Ok(())
}

async fn issue_token(db: &Database, user_id: i64) -> cot::Result<String> {
    let token = generate_token();
    ApiToken {
        id: Auto::auto(),
        user_id,
        token_hash: hash_token(&token),
        created_at: Utc::now().naive_utc(),
    }
    .save(db)
    .await?;
    Ok(token)
}

pub async fn register(db: Database, Json(request): Json<RegisterRequest>) -> cot::Result<Response> {
    let username = request.username.trim();
    let display_name = request.display_name.trim();

    if let Err(message) = validate_username(username)
        .and_then(|()| validate_display_name(display_name))
        .and_then(|()| validate_password(&request.password))
    {
        return ApiError::bad_request(message).into_response();
    }

    if DatabaseUser::get_by_username(&db, username)
        .await?
        .is_some()
    {
        return ApiError::conflict("El nombre de usuario ya está en uso.").into_response();
    }

    let mut transaction = db.begin().await?;
    let user = DatabaseUser::create_user(
        &mut transaction,
        username.to_owned(),
        Password::new(request.password),
    )
    .await?;
    UserProfile {
        id: Auto::auto(),
        user_id: user.id(),
        role: ROLE_USER.to_owned(),
        display_name: display_name.to_owned(),
        active: true,
        created_at: Utc::now().naive_utc(),
    }
    .save(&mut transaction)
    .await?;
    transaction.commit().await?;

    let token = issue_token(&db, user.id()).await?;
    let response = AuthResponse {
        token,
        token_type: "Bearer",
        user: UserView {
            id: user.id(),
            username: user.username().to_owned(),
            display_name: display_name.to_owned(),
            role: ROLE_USER,
            is_admin: false,
            active: true,
        },
    };

    Json(response)
        .with_status(StatusCode::CREATED)
        .into_response()
}

pub async fn login(db: Database, Json(request): Json<LoginRequest>) -> cot::Result<Response> {
    let credentials = DatabaseUserCredentials::new(
        request.username.trim().to_owned(),
        Password::new(request.password),
    );

    let Some(user) = DatabaseUser::authenticate(&db, &credentials).await? else {
        return ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Nombre de usuario o contraseña incorrectos.",
        )
        .into_response();
    };

    let user_id = user.id();
    let profile = query!(UserProfile, $user_id == user_id).get(&db).await?;
    let (display_name, role, active) = match profile {
        Some(profile) => {
            let role = profile.role();
            (profile.display_name, role, profile.active)
        }
        None => (user.username().to_owned(), Role::User, true),
    };

    if !active {
        return ApiError::new(
            StatusCode::FORBIDDEN,
            "La cuenta está desactivada. Contacta a un administrador.",
        )
        .into_response();
    }

    let token = issue_token(&db, user_id).await?;
    let response = AuthResponse {
        token,
        token_type: "Bearer",
        user: UserView {
            id: user_id,
            username: user.username().to_owned(),
            display_name,
            role: role.as_str(),
            is_admin: role == Role::Admin,
            active: true,
        },
    };

    Json(response).into_response()
}

pub async fn logout(db: Database, session: ApiSession) -> cot::Result<Response> {
    if session.user.is_none() {
        return ApiError::unauthorized().into_response();
    }
    let Some(token_hash) = session.token_hash else {
        return ApiError::unauthorized().into_response();
    };

    query!(ApiToken, $token_hash == token_hash)
        .delete(&db)
        .await?;
    StatusCode::NO_CONTENT.into_response()
}

pub async fn me(session: ApiSession) -> cot::Result<Response> {
    match require_user(&session) {
        Ok(user) => Json(user.view()).into_response(),
        Err(error) => error.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::{validate_display_name, validate_password, validate_username};

    #[test]
    fn username_rules() {
        assert!(validate_username("jperez").is_ok());
        assert!(validate_username("j.perez_01").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("nombre con espacios").is_err());
        assert!(validate_username("nombre@municipal").is_err());
    }

    #[test]
    fn display_name_rules() {
        assert!(validate_display_name("Juan Pérez").is_ok());
        assert!(validate_display_name("J").is_err());
    }

    #[test]
    fn password_rules() {
        assert!(validate_password("clave-segura").is_ok());
        assert!(validate_password("corta").is_err());
    }
}
