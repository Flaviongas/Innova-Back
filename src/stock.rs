//! Stock catalog and movement ledger.

use chrono::Utc;
use cot::db::{Auto, Database, DatabaseBackend, Model, Transaction, query};
use cot::json::Json;
use cot::request::extractors::{Path, UrlQuery};
use cot::response::{IntoResponse, Response};
use cot::StatusCode;
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiSession, require_admin};
use crate::models::{
    Emergency, EmergencyHelpType, StockItem, StockMovement, StockReason, HELP_OTRO, REASON_COMPRA,
};

/// Validate a stock item name: 2–100 chars.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
pub fn validate_item_name(name: &str) -> Result<(), &'static str> {
    let length = name.chars().count();
    if !(2..=100).contains(&length) {
        return Err("El nombre del insumo debe tener entre 2 y 100 caracteres.");
    }
    Ok(())
}

/// Validate a unit of presentation: 1–40 chars.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
pub fn validate_unit(unit: &str) -> Result<(), &'static str> {
    let length = unit.chars().count();
    if !(1..=40).contains(&length) {
        return Err("La unidad debe tener entre 1 y 40 caracteres.");
    }
    Ok(())
}

/// Parse a stock category: the help-type set minus `dinero`.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
#[must_use]
pub fn parse_stock_category(value: &str) -> Option<EmergencyHelpType> {
    match EmergencyHelpType::parse(value) {
        Some(EmergencyHelpType::Dinero) | None => None,
        Some(other) => Some(other),
    }
}

/// Apply a signed delta to a quantity, rejecting overflow and below-zero.
///
/// Returns `None` when the result would be negative or overflow.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
#[must_use]
pub fn apply_delta(quantity: i64, delta: i64) -> Option<i64> {
    quantity.checked_add(delta).filter(|next| *next >= 0)
}

fn format_timestamp(value: chrono::NaiveDateTime) -> String {
    value.format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Full view of a stock item for administrators.
#[derive(Debug, Clone, Serialize)]
pub struct StockItemView {
    pub id: i64,
    pub name: String,
    pub unit: String,
    pub category: &'static str,
    pub quantity: i64,
    pub threshold: i64,
    pub low_stock: bool,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// Full view of a stock movement for administrators.
#[derive(Debug, Clone, Serialize)]
pub struct StockMovementView {
    pub id: i64,
    pub item_id: i64,
    pub delta: i64,
    pub reason: String,
    pub note: Option<String>,
    pub emergency_code: Option<String>,
    pub created_by: i64,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct StockListResponse {
    pub items: Vec<StockItemView>,
}

impl StockItem {
    #[must_use]
    fn view(&self) -> StockItemView {
        // Records read from the database or just saved always carry a fixed
        // id; `Auto` only appears on not-yet-inserted instances.
        let id = match self.id {
            Auto::Fixed(id) => id,
            Auto::Auto => 0,
        };
        let category = parse_stock_category(&self.category)
            .map_or(HELP_OTRO, EmergencyHelpType::as_str);
        StockItemView {
            id,
            name: self.name.clone(),
            unit: self.unit.clone(),
            category,
            quantity: self.quantity,
            threshold: self.threshold,
            low_stock: self.low_stock(),
            active: self.active,
            created_at: format_timestamp(self.created_at),
            updated_at: format_timestamp(self.updated_at),
        }
    }
}

impl StockMovement {
    #[must_use]
    fn view(&self) -> StockMovementView {
        let id = match self.id {
            Auto::Fixed(id) => id,
            Auto::Auto => 0,
        };
        StockMovementView {
            id,
            item_id: self.item_id,
            delta: self.delta,
            reason: self.reason.clone(),
            note: self.note.clone(),
            emergency_code: self.emergency_code.clone(),
            created_by: self.created_by,
            created_at: format_timestamp(self.created_at),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateStockItemRequest {
    pub name: String,
    pub unit: String,
    pub category: String,
    pub quantity: i64,
    pub threshold: i64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStockItemRequest {
    pub name: Option<String>,
    pub unit: Option<String>,
    pub category: Option<String>,
    pub threshold: Option<i64>,
    pub active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMovementRequest {
    pub item_id: i64,
    pub delta: i64,
    pub reason: String,
    pub note: Option<String>,
    pub emergency_code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct StockListQuery {
    pub low_only: Option<bool>,
}

fn invalid_stock_category_error() -> ApiError {
    ApiError::bad_request(
        "La categoría debe ser una de: alimentos, higiene, abrigo, materiales, otro.",
    )
}

async fn find_item<DB: DatabaseBackend>(
    db: DB,
    id: i64,
) -> cot::Result<Result<StockItem, ApiError>> {
    let Some(item) = query!(StockItem, $id == id).get(db).await? else {
        return Ok(Err(ApiError::not_found(
            "No existe un insumo con ese identificador.",
        )));
    };
    Ok(Ok(item))
}

pub async fn create_item(
    db: Database,
    session: ApiSession,
    Json(request): Json<CreateStockItemRequest>,
) -> cot::Result<Response> {
    let admin = match require_admin(&session) {
        Ok(admin) => admin,
        Err(error) => return error.into_response(),
    };

    let name = request.name.trim().to_owned();
    if let Err(message) = validate_item_name(&name) {
        return ApiError::bad_request(message).into_response();
    }
    let name_lookup = name.clone();
    let unit = request.unit.trim().to_owned();
    if let Err(message) = validate_unit(&unit) {
        return ApiError::bad_request(message).into_response();
    }
    let Some(category) = parse_stock_category(request.category.trim()) else {
        return invalid_stock_category_error().into_response();
    };
    if request.quantity < 0 || request.threshold < 0 {
        return ApiError::bad_request(
            "La cantidad y el umbral deben ser mayores o iguales a cero.",
        )
        .into_response();
    }
    if query!(StockItem, $name == name_lookup).get(&db).await?.is_some() {
        return ApiError::conflict("Ya existe un insumo con ese nombre.").into_response();
    }

    let mut transaction = db.begin().await?;
    let now = Utc::now().naive_utc();
    let mut item = StockItem {
        id: Auto::auto(),
        name,
        unit,
        category: category.as_str().to_owned(),
        quantity: request.quantity,
        threshold: request.threshold,
        active: true,
        created_at: now,
        updated_at: now,
    };
    item.save(&mut transaction).await?;

    if request.quantity > 0 {
        let item_id = match item.id {
            Auto::Fixed(id) => id,
            Auto::Auto => 0,
        };
        let mut movement = StockMovement {
            id: Auto::auto(),
            item_id,
            delta: request.quantity,
            reason: REASON_COMPRA.to_owned(),
            note: Some("Stock inicial".to_owned()),
            emergency_code: None,
            created_by: admin.user_id,
            created_at: now,
        };
        movement.save(&mut transaction).await?;
    }
    transaction.commit().await?;

    Json(item.view())
        .with_status(StatusCode::CREATED)
        .into_response()
}

pub async fn list_items(
    db: Database,
    session: ApiSession,
    UrlQuery(query): UrlQuery<StockListQuery>,
) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let mut records = StockItem::objects().all(&db).await?;
    records.sort_by_key(|record| record.name.clone());
    let mut items = records
        .iter()
        .map(StockItem::view)
        .collect::<Vec<StockItemView>>();
    if query.low_only.unwrap_or(false) {
        items.retain(|item| item.low_stock);
    }
    Json(StockListResponse { items }).into_response()
}

pub async fn update_item(
    db: Database,
    session: ApiSession,
    Path(id): Path<i64>,
    Json(request): Json<UpdateStockItemRequest>,
) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let mut record = match find_item(&db, id).await? {
        Ok(record) => record,
        Err(error) => return error.into_response(),
    };

    if let Some(name) = request.name.as_deref() {
        let name = name.trim().to_owned();
        if let Err(message) = validate_item_name(&name) {
            return ApiError::bad_request(message).into_response();
        }
        let name_lookup = name.clone();
        if query!(StockItem, $name == name_lookup)
            .get(&db)
            .await?
            .is_some_and(|other| {
                !matches!(other.id, Auto::Fixed(other_id) if other_id == id)
            })
        {
            return ApiError::conflict("Ya existe un insumo con ese nombre.").into_response();
        }
        record.name = name;
    }
    if let Some(unit) = request.unit.as_deref() {
        let unit = unit.trim().to_owned();
        if let Err(message) = validate_unit(&unit) {
            return ApiError::bad_request(message).into_response();
        }
        record.unit = unit;
    }
    if let Some(category) = request.category.as_deref() {
        let Some(parsed) = parse_stock_category(category.trim()) else {
            return invalid_stock_category_error().into_response();
        };
        parsed.as_str().clone_into(&mut record.category);
    }
    if let Some(threshold) = request.threshold {
        if threshold < 0 {
            return ApiError::bad_request("El umbral debe ser mayor o igual a cero.")
                .into_response();
        }
        record.threshold = threshold;
    }
    if let Some(active) = request.active {
        record.active = active;
    }

    record.updated_at = Utc::now().naive_utc();
    record.save(&db).await?;
    Json(record.view()).into_response()
}

/// Apply a validated movement inside the caller's transaction.
async fn apply_movement(
    transaction: &mut Transaction<'_>,
    admin_id: i64,
    item: &mut StockItem,
    delta: i64,
    reason: StockReason,
    note: Option<String>,
    emergency_code: Option<String>,
) -> cot::Result<Result<StockMovementView, ApiError>> {
    let Some(next) = apply_delta(item.quantity, delta) else {
        return Ok(Err(ApiError::bad_request(
            "No hay suficiente stock para ese movimiento.",
        )));
    };
    let now = Utc::now().naive_utc();
    item.quantity = next;
    item.updated_at = now;
    item.save(&mut *transaction).await?;

    let mut movement = StockMovement {
        id: Auto::auto(),
        item_id: match item.id {
            Auto::Fixed(id) => id,
            Auto::Auto => 0,
        },
        delta,
        reason: reason.as_str().to_owned(),
        note,
        emergency_code,
        created_by: admin_id,
        created_at: now,
    };
    movement.save(&mut *transaction).await?;
    Ok(Ok(movement.view()))
}

pub async fn create_movement(
    db: Database,
    session: ApiSession,
    Json(request): Json<CreateMovementRequest>,
) -> cot::Result<Response> {
    let admin = match require_admin(&session) {
        Ok(admin) => admin,
        Err(error) => return error.into_response(),
    };

    let Some(reason) = StockReason::parse(request.reason.trim()) else {
        return ApiError::bad_request(
            "El motivo debe ser uno de: compra, entrega, ajuste, regularizacion.",
        )
        .into_response();
    };
    if request.delta == 0 {
        return ApiError::bad_request("El movimiento debe ser distinto de cero.").into_response();
    }
    let note = request
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(ToOwned::to_owned);
    let emergency_code = match request.emergency_code.as_deref() {
        None => None,
        Some(code) => {
            let normalized = crate::emergencies::normalize_code(code);
            if normalized.is_empty() {
                None
            } else {
                let lookup = normalized.clone();
                if query!(Emergency, $code == lookup)
                    .get(&db)
                    .await?
                    .is_none()
                {
                    return ApiError::not_found("No existe una emergencia con ese código.")
                        .into_response();
                }
                Some(normalized)
            }
        }
    };

    let mut transaction = db.begin().await?;
    let mut item = match find_item(&mut transaction, request.item_id).await? {
        Ok(item) => item,
        Err(error) => return error.into_response(),
    };
    if !item.active {
        return ApiError::bad_request(
            "El insumo está retirado; registra un ajuste sobre un insumo activo.",
        )
        .into_response();
    }

    let view = match apply_movement(
        &mut transaction,
        admin.user_id,
        &mut item,
        request.delta,
        reason,
        note,
        emergency_code,
    )
    .await?
    {
        Ok(view) => view,
        Err(error) => return error.into_response(),
    };
    transaction.commit().await?;

    Json(view).with_status(StatusCode::CREATED).into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        apply_delta, parse_stock_category, validate_item_name, validate_unit,
    };
    use crate::models::{EmergencyHelpType, StockReason};

    #[test]
    fn item_name_rules() {
        assert!(validate_item_name("Colchoneta 1 plaza").is_ok());
        assert!(validate_item_name("X").is_err());
        assert!(validate_item_name(&"a".repeat(101)).is_err());
    }

    #[test]
    fn unit_rules() {
        assert!(validate_unit("saco 25kg").is_ok());
        assert!(validate_unit("").is_err());
        assert!(validate_unit(&"a".repeat(41)).is_err());
    }

    #[test]
    fn stock_categories_exclude_money() {
        assert_eq!(
            parse_stock_category("alimentos"),
            Some(EmergencyHelpType::Alimentos)
        );
        assert_eq!(parse_stock_category("materiales"), Some(EmergencyHelpType::Materiales));
        assert_eq!(parse_stock_category("dinero"), None);
        assert_eq!(parse_stock_category("volcan"), None);
    }

    #[test]
    fn reason_round_trip() {
        for value in ["compra", "entrega", "ajuste", "regularizacion"] {
            assert!(StockReason::parse(value).is_some());
        }
        assert_eq!(StockReason::parse("robo"), None);
    }

    #[test]
    fn delta_application() {
        assert_eq!(apply_delta(10, -3), Some(7));
        assert_eq!(apply_delta(10, 5), Some(15));
        assert_eq!(apply_delta(2, -5), None);
        assert_eq!(apply_delta(0, -1), None);
        assert_eq!(apply_delta(i64::MAX, 1), None);
        assert_eq!(apply_delta(5, 0), Some(5));
    }
}
