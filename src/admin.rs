//! Admin-only endpoints: account listing, stats, roles and access status.

use std::collections::HashMap;

use cot::auth::db::DatabaseUser;
use cot::db::{Database, Model, query};
use cot::json::Json;
use cot::request::extractors::Path;
use cot::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiSession, UserView, require_admin};
use crate::models::{ApiToken, ROLE_ADMIN, ROLE_USER, Role, UserProfile};

#[derive(Debug, Serialize)]
pub struct UsersResponse {
    pub users: Vec<UserView>,
}

#[derive(Debug, Serialize)]
pub struct StatsResponse {
    pub total: usize,
    pub admins: usize,
    pub active: usize,
    pub disabled: usize,
}

#[derive(Debug, Deserialize)]
pub struct RoleRequest {
    pub role: String,
}

#[derive(Debug, Deserialize)]
pub struct StatusRequest {
    pub active: bool,
}

async fn load_users(db: &Database) -> cot::Result<Vec<UserView>> {
    let profiles = UserProfile::objects().all(db).await?;
    let users: HashMap<i64, DatabaseUser> = DatabaseUser::objects()
        .all(db)
        .await?
        .into_iter()
        .map(|user| (user.id(), user))
        .collect();

    let mut views: Vec<UserView> = profiles
        .iter()
        .filter_map(|profile| {
            let user = users.get(&profile.user_id)?;
            Some(UserView {
                id: profile.user_id,
                username: user.username().to_owned(),
                display_name: profile.display_name.clone(),
                role: profile.role().as_str(),
                is_admin: profile.is_admin(),
                active: profile.active,
            })
        })
        .collect();
    views.sort_by_key(|user| (!user.is_admin, user.display_name.to_lowercase()));
    Ok(views)
}

pub async fn list_users(db: Database, session: ApiSession) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let users = load_users(&db).await?;
    Json(UsersResponse { users }).into_response()
}

pub async fn stats(db: Database, session: ApiSession) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let users = load_users(&db).await?;
    let response = StatsResponse {
        total: users.len(),
        admins: users.iter().filter(|user| user.is_admin).count(),
        active: users.iter().filter(|user| user.active).count(),
        disabled: users.iter().filter(|user| !user.active).count(),
    };
    Json(response).into_response()
}

async fn updated_view(
    db: &Database,
    profile: &UserProfile,
) -> cot::Result<Result<UserView, ApiError>> {
    let Some(user) = DatabaseUser::get_by_id(db, profile.user_id).await? else {
        return Ok(Err(ApiError::not_found("La cuenta indicada ya no existe.")));
    };
    Ok(Ok(UserView {
        id: profile.user_id,
        username: user.username().to_owned(),
        display_name: profile.display_name.clone(),
        role: profile.role().as_str(),
        is_admin: profile.is_admin(),
        active: profile.active,
    }))
}

pub async fn update_role(
    db: Database,
    session: ApiSession,
    Path(user_id): Path<i64>,
    Json(request): Json<RoleRequest>,
) -> cot::Result<Response> {
    let admin = match require_admin(&session) {
        Ok(admin) => admin,
        Err(error) => return error.into_response(),
    };

    if admin.user_id == user_id {
        return ApiError::bad_request("No puedes cambiar tu propio rol.").into_response();
    }

    let role = match request.role.as_str() {
        ROLE_ADMIN => Role::Admin,
        ROLE_USER => Role::User,
        _ => {
            return ApiError::bad_request("El rol debe ser `admin` o `user`.").into_response();
        }
    };

    let Some(mut profile) = query!(UserProfile, $user_id == user_id).get(&db).await? else {
        return ApiError::not_found("La cuenta indicada no existe.").into_response();
    };
    role.as_str().clone_into(&mut profile.role);
    profile.save(&db).await?;

    match updated_view(&db, &profile).await? {
        Ok(view) => Ok(Json(view).into_response()?),
        Err(error) => error.into_response(),
    }
}

pub async fn update_status(
    db: Database,
    session: ApiSession,
    Path(user_id): Path<i64>,
    Json(request): Json<StatusRequest>,
) -> cot::Result<Response> {
    let admin = match require_admin(&session) {
        Ok(admin) => admin,
        Err(error) => return error.into_response(),
    };

    if admin.user_id == user_id {
        return ApiError::bad_request("No puedes desactivar tu propia cuenta.").into_response();
    }

    let Some(mut profile) = query!(UserProfile, $user_id == user_id).get(&db).await? else {
        return ApiError::not_found("La cuenta indicada no existe.").into_response();
    };

    let mut transaction = db.begin().await?;
    profile.active = request.active;
    profile.save(&mut transaction).await?;
    if !request.active {
        // Deactivation revokes every token, so reactivation requires a fresh login.
        query!(ApiToken, $user_id == user_id)
            .delete(&mut transaction)
            .await?;
    }
    transaction.commit().await?;

    match updated_view(&db, &profile).await? {
        Ok(view) => Ok(Json(view).into_response()?),
        Err(error) => error.into_response(),
    }
}
