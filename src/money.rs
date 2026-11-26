//! Cash-aid recording: append-only money deliveries linked to emergencies.

use chrono::Utc;
use cot::db::{Auto, Database, Model, query};
use cot::json::Json;
use cot::request::extractors::Path;
use cot::response::{IntoResponse, Response};
use cot::StatusCode;
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiSession, require_admin};
use crate::models::{Emergency, MoneyMovement, MoneyReason};

#[derive(Debug, Deserialize)]
pub struct RecordMoneyRequest {
    pub amount_clp: i64,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MoneyMovementView {
    pub id: i64,
    pub emergency_code: String,
    pub amount_clp: i64,
    pub reason: String,
    pub note: Option<String>,
    pub created_by: i64,
    pub created_at: String,
}

fn format_timestamp(value: chrono::NaiveDateTime) -> String {
    value.format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Record cash delivered against an existing emergency.
///
/// The cash ledger is independent of stock and state: this only inserts a
/// money movement and refreshes the emergency's `updated_at`.
pub async fn record_money_delivery(
    db: Database,
    session: ApiSession,
    Path(id): Path<i64>,
    Json(request): Json<RecordMoneyRequest>,
) -> cot::Result<Response> {
    let admin = match require_admin(&session) {
        Ok(admin) => admin,
        Err(error) => return error.into_response(),
    };

    if request.amount_clp <= 0 {
        return ApiError::bad_request("El monto debe ser un entero positivo en pesos.")
            .into_response();
    }

    let mut transaction = db.begin().await?;
    let Some(mut emergency) = query!(Emergency, $id == id).get(&mut transaction).await? else {
        return ApiError::not_found("No existe una emergencia con ese identificador.")
            .into_response();
    };

    let now = Utc::now().naive_utc();
    let note = request
        .note
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    let mut movement = MoneyMovement {
        id: Auto::auto(),
        emergency_code: emergency.code.clone(),
        amount_clp: request.amount_clp,
        reason: MoneyReason::Entrega.as_str().to_owned(),
        note,
        created_by: admin.user_id,
        created_at: now,
    };
    movement.save(&mut transaction).await?;

    emergency.updated_at = now;
    emergency.save(&mut transaction).await?;
    transaction.commit().await?;

    let movement_id = match movement.id {
        Auto::Fixed(id) => id,
        Auto::Auto => 0,
    };
    Json(MoneyMovementView {
        id: movement_id,
        emergency_code: movement.emergency_code,
        amount_clp: movement.amount_clp,
        reason: movement.reason,
        note: movement.note,
        created_by: movement.created_by,
        created_at: format_timestamp(movement.created_at),
    })
    .with_status(StatusCode::CREATED)
    .into_response()
}
