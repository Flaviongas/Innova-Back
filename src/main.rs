mod admin;
mod api;
mod auth;
mod cors;
mod dashboard;
mod emergencies;
mod macrosectores;
mod migrations;
mod models;
mod money;
mod seed;
mod stock;

#[cfg(test)]
mod tests;

use std::env;

use async_trait::async_trait;
use chrono::Utc;
use cot::auth::db::{DatabaseUser, DatabaseUserApp};
use cot::cli::CliMetadata;
use cot::common_types::Password;
use cot::db::migrations::SyncDynMigration;
use cot::db::{Auto, Database, Model, query};
use cot::error::handler::{DynErrorPageHandler, RequestError};
use cot::json::Json;
use cot::project::RegisterAppsContext;
use cot::response::IntoResponse;
use cot::router::method::{get, patch, post};
use cot::router::{Route, Router};
use cot::{App, AppBuilder, Project, ProjectContext, StatusCode};
use serde::Serialize;

use crate::api::ErrorBody;
use crate::models::{ROLE_ADMIN, UserProfile};

#[derive(Debug, Serialize)]
struct ServiceInfo {
    service: &'static str,
    version: &'static str,
    authentication: &'static str,
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
}

async fn index() -> Json<ServiceInfo> {
    Json(ServiceInfo {
        service: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        authentication: "Authorization: Bearer <token>",
    })
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

struct InnovaBackApp;

struct AdminSeed {
    username: String,
    password: String,
    display_name: String,
}

impl AdminSeed {
    fn from_env() -> Self {
        Self {
            username: env::var("ADMIN_USERNAME").unwrap_or_else(|_| "admin".to_owned()),
            password: env::var("ADMIN_PASSWORD").unwrap_or_else(|_| "admin1234".to_owned()),
            display_name: env::var("ADMIN_DISPLAY_NAME")
                .unwrap_or_else(|_| "Administrador".to_owned()),
        }
    }
}

async fn seed_admin(db: &Database, seed: &AdminSeed) -> cot::Result<()> {
    let mut transaction = db.begin().await?;

    let existing = DatabaseUser::get_by_username(&mut transaction, &seed.username).await?;
    if let Some(user) = existing {
        let user_id = user.id();
        let profile = query!(UserProfile, $user_id == user_id)
            .get(&mut transaction)
            .await?;
        if profile.is_none() {
            UserProfile {
                id: Auto::auto(),
                user_id,
                role: ROLE_ADMIN.to_owned(),
                display_name: seed.display_name.clone(),
                active: true,
                created_at: Utc::now().naive_utc(),
            }
            .save(&mut transaction)
            .await?;
        }
    } else {
        let user = DatabaseUser::create_user(
            &mut transaction,
            seed.username.clone(),
            Password::new(seed.password.as_str()),
        )
        .await?;
        UserProfile {
            id: Auto::auto(),
            user_id: user.id(),
            role: ROLE_ADMIN.to_owned(),
            display_name: seed.display_name.clone(),
            active: true,
            created_at: Utc::now().naive_utc(),
        }
        .save(&mut transaction)
        .await?;

        println!(
            "Created initial administrator `{}`. \
             Set ADMIN_USERNAME/ADMIN_PASSWORD before the first run to customize it.",
            seed.username
        );
    }

    transaction.commit().await?;
    Ok(())
}

#[async_trait]
impl App for InnovaBackApp {
    fn name(&self) -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn migrations(&self) -> Vec<Box<SyncDynMigration>> {
        cot::db::migrations::wrap_migrations(migrations::MIGRATIONS)
    }

    fn router(&self) -> Router {
        // Keep docs/routes.md in sync when adding or changing routes.
        Router::with_urls([
            Route::with_handler_and_name("/", get(index), "index"),
            Route::with_handler_and_name("/api/health", get(health), "health"),
            Route::with_handler_and_name("/api/auth/register", post(auth::register), "register"),
            Route::with_handler_and_name("/api/auth/login", post(auth::login), "login"),
            Route::with_handler_and_name("/api/auth/logout", post(auth::logout), "logout"),
            Route::with_handler_and_name("/api/me", get(auth::me), "me"),
            Route::with_handler_and_name("/api/admin/users", get(admin::list_users), "admin_users"),
            Route::with_handler_and_name("/api/admin/stats", get(admin::stats), "admin_stats"),
            Route::with_handler_and_name(
                "/api/admin/dashboard",
                get(dashboard::dashboard),
                "admin_dashboard",
            ),
            Route::with_handler_and_name(
                "/api/admin/users/{id}/role",
                patch(admin::update_role),
                "admin_update_role",
            ),
            Route::with_handler_and_name(
                "/api/admin/users/{id}/status",
                patch(admin::update_status),
                "admin_update_status",
            ),
            Route::with_handler_and_name(
                "/api/admin/emergencies",
                post(emergencies::create_emergency).get(emergencies::list_emergencies),
                "admin_emergencies",
            ),
            Route::with_handler_and_name(
                "/api/admin/emergencies/{id}",
                patch(emergencies::update_emergency),
                "admin_update_emergency",
            ),
            Route::with_handler_and_name(
                "/api/admin/emergencies/{id}/state",
                patch(emergencies::update_emergency_state),
                "admin_update_emergency_state",
            ),
            Route::with_handler_and_name(
                "/api/emergencies/lookup",
                get(emergencies::lookup_emergency),
                "emergency_lookup",
            ),
            Route::with_handler_and_name(
                "/api/geo/macrosectores",
                get(macrosectores::raw_geojson),
                "geo_macrosectores",
            ),
            Route::with_handler_and_name(
                "/api/macrosectores",
                get(macrosectores::list_macrosectores),
                "macrosectores",
            ),
            Route::with_handler_and_name(
                "/api/macrosectores/locate",
                get(macrosectores::locate_macrosector),
                "macrosector_locate",
            ),
            Route::with_handler_and_name(
                "/api/admin/emergencies/{id}/deliveries",
                post(emergencies::record_delivery),
                "admin_record_delivery",
            ),
            Route::with_handler_and_name(
                "/api/admin/emergencies/{id}/money-deliveries",
                post(money::record_money_delivery),
                "admin_record_money_delivery",
            ),
            Route::with_handler_and_name(
                "/api/admin/stock/items",
                post(stock::create_item).get(stock::list_items),
                "admin_stock_items",
            ),
            Route::with_handler_and_name(
                "/api/admin/stock/items/{id}",
                patch(stock::update_item),
                "admin_update_stock_item",
            ),
            Route::with_handler_and_name(
                "/api/admin/stock/movements",
                post(stock::create_movement),
                "admin_create_movement",
            ),
        ])
    }

    /// Creates the initial administrator account on first boot.
    ///
    /// Credentials come from `ADMIN_USERNAME` / `ADMIN_PASSWORD` and fall back
    /// to development defaults. Set the environment variables before the first
    /// run to customize them.
    async fn init(&self, context: &mut ProjectContext) -> cot::Result<()> {
        crate::macrosectores::ensure_loaded()?;
        seed_admin(context.database(), &AdminSeed::from_env()).await?;
        crate::seed::seed_demo(context.database()).await
    }
}

struct InnovaBackProject;

impl Project for InnovaBackProject {
    fn cli_metadata(&self) -> CliMetadata {
        cot::cli::metadata!()
    }

    fn register_apps(&self, apps: &mut AppBuilder, _context: &RegisterAppsContext) {
        apps.register_with_views(InnovaBackApp, "");
        apps.register(DatabaseUserApp::new());
    }

    fn middlewares(
        &self,
        handler: cot::project::RootHandlerBuilder,
        _context: &cot::project::MiddlewareContext,
    ) -> cot::project::RootHandler {
        handler.middleware(crate::cors::cors_layer()).build()
    }

    fn error_handler(&self) -> DynErrorPageHandler {
        DynErrorPageHandler::new(api_error_handler)
    }
}

async fn api_error_handler(error: RequestError) -> impl IntoResponse {
    let status = error.status_code();
    let message = match status {
        StatusCode::BAD_REQUEST => "Solicitud inválida. Revisa el JSON enviado.".to_owned(),
        StatusCode::UNAUTHORIZED => "Autenticación requerida.".to_owned(),
        StatusCode::FORBIDDEN => "No tienes permiso para realizar esta operación.".to_owned(),
        StatusCode::NOT_FOUND => "Recurso no encontrado.".to_owned(),
        StatusCode::METHOD_NOT_ALLOWED => "Método HTTP no permitido para esta ruta.".to_owned(),
        StatusCode::UNSUPPORTED_MEDIA_TYPE => {
            "El cuerpo debe enviarse con Content-Type: application/json.".to_owned()
        }
        status if status.is_server_error() => "Error interno del servidor.".to_owned(),
        _ => error.to_string(),
    };

    Json(ErrorBody { error: message }).with_status(status)
}

#[cot::main]
fn main() -> impl Project {
    InnovaBackProject
}
