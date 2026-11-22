//! Emergency records: admin management and public lookup by short code.

use chrono::Utc;
use cot::db::{Auto, Database, DatabaseBackend, Model, query};
use cot::json::Json;
use cot::request::extractors::{Path, UrlQuery};
use cot::response::{IntoResponse, Response};
use cot::StatusCode;
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiSession, require_admin};
use crate::models::{
    DeliveredLine, DeliveredLineView, Emergency, EmergencyCategory, EmergencyHelpType,
    EmergencyState, StockItem, StockMovement, StockReason,
};
use crate::stock::apply_delta;

const CODE_PREFIX: &str = "TMO";
const CODE_GROUP_LEN: usize = 4;
const CODE_ATTEMPTS: usize = 8;

/// Crockford Base32 without ambiguous characters (`0/O`, `1/I/L`).
const CROCKFORD_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Map a byte to a Crockford character using only the low 5 bits.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn crockford_char(value: u8) -> char {
    let masked = value & 31;
    CROCKFORD_ALPHABET
        .get(usize::from(masked))
        .map_or('0', |byte| char::from(*byte))
}

fn random_group() -> String {
    core::iter::repeat_with(|| crockford_char(rand::random::<u8>()))
        .take(CODE_GROUP_LEN)
        .collect()
}

/// Generate a short public code like `TMO-X7K2-Q9P4`.
#[must_use]
pub fn generate_emergency_code() -> String {
    format!("{CODE_PREFIX}-{}-{}", random_group(), random_group())
}

/// Normalize a lookup code to the canonical `TMO-XXXX-XXXX` shape: uppercase,
/// ignore spaces, hyphens and tabs wherever they appear, then re-insert the
/// separators. Malformed input normalizes to something that matches nothing.
///
/// Kept outside the `no-panic` gate on purpose: building the normalized
/// `String` allocates, and the linker cannot prove allocation panic-free
/// (same rationale as `hash_token` in `api.rs`).
#[must_use]
pub fn normalize_code(value: &str) -> String {
    let mut normalized = String::new();
    for (index, character) in value
        .chars()
        .filter(|character| !matches!(character, ' ' | '-' | '\t'))
        .flat_map(char::to_uppercase)
        .enumerate()
    {
        if index == 3 || index == 7 {
            normalized.push('-');
        }
        normalized.push(character);
    }
    normalized
}

#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn contains_rut_like(value: &str) -> bool {
    let mut previous: Option<char> = None;
    let mut before_previous_is_digit = false;
    for current in value.chars() {
        if (current.is_ascii_digit() || current == 'k' || current == 'K')
            && previous == Some('-')
            && before_previous_is_digit
        {
            return true;
        }
        before_previous_is_digit = previous.is_some_and(|previous| previous.is_ascii_digit());
        previous = Some(current);
    }
    false
}

#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
fn contains_long_digit_run(value: &str) -> bool {
    value
        .chars()
        .filter(char::is_ascii_digit)
        .count()
        >= 8
}

/// Validate an emergency title: 3–120 chars, no RUTs, no phone numbers.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
pub fn validate_title(title: &str) -> Result<(), &'static str> {
    let length = title.chars().count();
    if !(3..=120).contains(&length) {
        return Err("El título debe tener entre 3 y 120 caracteres.");
    }
    if contains_rut_like(title) {
        return Err("El título no debe contener RUTs de personas.");
    }
    if contains_long_digit_run(title) {
        return Err("El título no debe contener números de teléfono.");
    }
    Ok(())
}

/// Validate an emergency address: 3–200 chars of free text.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
pub fn validate_address(address: &str) -> Result<(), &'static str> {
    let length = address.chars().count();
    if !(3..=200).contains(&length) {
        return Err("La dirección debe tener entre 3 y 200 caracteres.");
    }
    Ok(())
}

/// Validate a latitude in degrees: finite and within −90 to 90.
///
/// The explicit `is_finite` check matters: NaN fails every comparison, so a
/// bare range check would let it through.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
pub fn validate_latitude(latitude: f64) -> Result<(), &'static str> {
    if !latitude.is_finite() || !(-90.0..=90.0).contains(&latitude) {
        return Err("La latitud debe estar entre −90 y 90.");
    }
    Ok(())
}

/// Validate a longitude in degrees: finite and within −180 to 180.
#[cfg_attr(not(debug_assertions), no_panic::no_panic)]
#[inline(never)]
pub fn validate_longitude(longitude: f64) -> Result<(), &'static str> {
    if !longitude.is_finite() || !(-180.0..=180.0).contains(&longitude) {
        return Err("La longitud debe estar entre −180 y 180.");
    }
    Ok(())
}

fn format_timestamp(value: chrono::NaiveDateTime) -> String {
    value.format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Full record view for administrators.
#[derive(Debug, Clone, Serialize)]
pub struct EmergencyView {
    pub id: i64,
    pub code: String,
    pub category: &'static str,
    pub help_type: &'static str,
    pub title: String,
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
    pub macrosector: Option<String>,
    pub delivered: Vec<DeliveredLineView>,
    pub state: &'static str,
    pub created_by: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// Public view: every stored field, no personal data by construction.
#[derive(Debug, Clone, Serialize)]
pub struct EmergencyPublicView {
    pub code: String,
    pub category: &'static str,
    pub help_type: &'static str,
    pub title: String,
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
    pub macrosector: Option<String>,
    pub delivered: Vec<DeliveredLineView>,
    pub state: &'static str,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct EmergencyListResponse {
    pub emergencies: Vec<EmergencyView>,
}

impl Emergency {
    #[must_use]
    fn admin_view(&self) -> EmergencyView {
        // Records read from the database or just saved always carry a fixed
        // id; `Auto` only appears on not-yet-inserted instances.
        let id = match self.id {
            Auto::Fixed(id) => id,
            Auto::Auto => 0,
        };
        EmergencyView {
            id,
            code: self.code.clone(),
            category: self.category().as_str(),
            help_type: self.help_type().as_str(),
            title: self.title.clone(),
            address: self.address.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            macrosector: self.macrosector.clone(),
            delivered: delivered_lines(&self.delivered),
            state: self.state().as_str(),
            created_by: self.created_by,
            created_at: format_timestamp(self.created_at),
            updated_at: format_timestamp(self.updated_at),
        }
    }

    #[must_use]
    fn public_view(&self) -> EmergencyPublicView {
        EmergencyPublicView {
            code: self.code.clone(),
            category: self.category().as_str(),
            help_type: self.help_type().as_str(),
            title: self.title.clone(),
            address: self.address.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            macrosector: self.macrosector.clone(),
            delivered: delivered_lines(&self.delivered),
            state: self.state().as_str(),
            created_at: format_timestamp(self.created_at),
            updated_at: format_timestamp(self.updated_at),
        }
    }
}

/// Parse the stored delivered lines. Corrupt data degrades to an empty list;
/// only this service ever writes the column, in a validated shape.
fn delivered_lines(raw: &str) -> Vec<DeliveredLineView> {
    serde_json::from_str::<Vec<DeliveredLine>>(raw)
        .unwrap_or_default()
        .into_iter()
        .map(|line| DeliveredLineView {
            item: line.item,
            quantity: line.quantity,
        })
        .collect()
}

#[derive(Debug, Deserialize)]
pub struct CreateEmergencyRequest {
    pub category: String,
    pub help_type: String,
    pub title: String,
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
    pub state: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEmergencyRequest {
    pub category: Option<String>,
    pub help_type: Option<String>,
    pub title: Option<String>,
    pub address: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEmergencyStateRequest {
    pub state: String,
}

#[derive(Debug, Deserialize)]
pub struct DeliveryLineRequest {
    pub item_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Deserialize)]
pub struct RecordDeliveryRequest {
    pub lines: Vec<DeliveryLineRequest>,
}

fn invalid_delivery_error() -> ApiError {
    ApiError::bad_request(
        "Cada línea debe indicar un insumo vigente y una cantidad mayor a cero.",
    )
}

/// Record handed-over goods: validate everything, then move all stock in one
/// transaction. The emergency state is never touched here.
pub async fn record_delivery(
    db: Database,
    session: ApiSession,
    Path(id): Path<i64>,
    Json(request): Json<RecordDeliveryRequest>,
) -> cot::Result<Response> {
    let admin = match require_admin(&session) {
        Ok(admin) => admin,
        Err(error) => return error.into_response(),
    };

    if request.lines.is_empty() {
        return ApiError::bad_request("La entrega debe incluir al menos una línea.")
            .into_response();
    }

    let mut transaction = db.begin().await?;
    let mut record = match find_emergency(&mut transaction, id).await? {
        Ok(record) => record,
        Err(error) => return error.into_response(),
    };

    // Validate every line before moving any stock.
    let mut prepared: Vec<(StockItem, i64)> = Vec::new();
    for line in &request.lines {
        if line.quantity <= 0 {
            return invalid_delivery_error().into_response();
        }
        let item_id = line.item_id;
        let Some(item) = query!(StockItem, $id == item_id)
            .get(&mut transaction)
            .await?
        else {
            return invalid_delivery_error().into_response();
        };
        if !item.active {
            return ApiError::bad_request(
                "El insumo está retirado; usa un insumo vigente.",
            )
            .into_response();
        }
        let Some(outbound) = line.quantity.checked_neg() else {
            return invalid_delivery_error().into_response();
        };
        if apply_delta(item.quantity, outbound).is_none() {
            return ApiError::bad_request(
                "No hay suficiente stock para una de las líneas.",
            )
            .into_response();
        }
        prepared.push((item, line.quantity));
    }

    // All lines are valid: move stock, log movements, extend the record.
    let mut delivered = serde_json::from_str::<Vec<DeliveredLine>>(&record.delivered)
        .unwrap_or_default();
    let now = Utc::now().naive_utc();
    for (mut item, quantity) in prepared {
        let Some(outbound) = quantity.checked_neg() else {
            return invalid_delivery_error().into_response();
        };
        let Some(next) = apply_delta(item.quantity, outbound) else {
            return ApiError::bad_request("No hay suficiente stock para una de las líneas.")
                .into_response();
        };
        item.quantity = next;
        item.updated_at = now;
        item.save(&mut transaction).await?;

        let item_id = match item.id {
            Auto::Fixed(id) => id,
            Auto::Auto => 0,
        };
        let mut movement = StockMovement {
            id: Auto::auto(),
            item_id,
            delta: outbound,
            reason: StockReason::Entrega.as_str().to_owned(),
            note: None,
            emergency_code: Some(record.code.clone()),
            created_by: admin.user_id,
            created_at: now,
        };
        movement.save(&mut transaction).await?;

        delivered.push(DeliveredLine {
            item_id,
            item: item.name.clone(),
            quantity,
        });
    }

    let Ok(serialized) = serde_json::to_string(&delivered) else {
        return ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se pudo registrar la entrega.",
        )
        .into_response();
    };
    record.delivered = serialized;
    record.updated_at = now;
    record.save(&mut transaction).await?;
    transaction.commit().await?;

    Json(record.admin_view()).into_response()
}

#[derive(Debug, Deserialize)]
pub struct LookupQuery {
    pub code: String,
}

fn invalid_category_error() -> ApiError {
    ApiError::bad_request(
        "La categoría debe ser una de: incendio, terremoto, inundacion, temporal, otro.",
    )
}

fn invalid_help_type_error() -> ApiError {
    ApiError::bad_request(
        "El tipo de ayuda debe ser uno de: alimentos, higiene, abrigo, dinero, materiales, otro.",
    )
}

fn invalid_state_error() -> ApiError {
    ApiError::bad_request("El estado debe ser uno de: recibida, en_proceso, entregada.")
}

pub async fn create_emergency(
    db: Database,
    session: ApiSession,
    Json(request): Json<CreateEmergencyRequest>,
) -> cot::Result<Response> {
    let admin = match require_admin(&session) {
        Ok(admin) => admin,
        Err(error) => return error.into_response(),
    };

    let Some(category) = EmergencyCategory::parse(request.category.trim()) else {
        return invalid_category_error().into_response();
    };
    let Some(help_type) = EmergencyHelpType::parse(request.help_type.trim()) else {
        return invalid_help_type_error().into_response();
    };
    let title = request.title.trim().to_owned();
    if let Err(message) = validate_title(&title) {
        return ApiError::bad_request(message).into_response();
    }
    let address = request.address.trim().to_owned();
    if let Err(message) = validate_address(&address) {
        return ApiError::bad_request(message).into_response();
    }
    if let Err(message) = validate_latitude(request.latitude) {
        return ApiError::bad_request(message).into_response();
    }
    if let Err(message) = validate_longitude(request.longitude) {
        return ApiError::bad_request(message).into_response();
    }
    let state = match request.state.as_deref() {
        None => EmergencyState::Recibida,
        Some(value) => match EmergencyState::parse(value.trim()) {
            Some(state) => state,
            None => return invalid_state_error().into_response(),
        },
    };

    for _ in 0..CODE_ATTEMPTS {
        let code = generate_emergency_code();
        let lookup = code.clone();
        if query!(Emergency, $code == lookup).get(&db).await?.is_some() {
            continue;
        }
        let now = Utc::now().naive_utc();
        let macrosector =
            crate::macrosectores::locate_id(request.longitude, request.latitude)?;
        let mut record = Emergency {
            id: Auto::auto(),
            code,
            category: category.as_str().to_owned(),
            help_type: help_type.as_str().to_owned(),
            title,
            address,
            latitude: request.latitude,
            longitude: request.longitude,
            macrosector,
            delivered: "[]".to_owned(),
            state: state.as_str().to_owned(),
            created_by: admin.user_id,
            created_at: now,
            updated_at: now,
        };
        record.save(&db).await?;
        return Json(record.admin_view())
            .with_status(StatusCode::CREATED)
            .into_response();
    }

    ApiError::new(
        StatusCode::INTERNAL_SERVER_ERROR,
        "No se pudo generar un código único. Inténtalo de nuevo.",
    )
    .into_response()
}

pub async fn list_emergencies(db: Database, session: ApiSession) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let mut records = Emergency::objects().all(&db).await?;
    records.sort_by_key(|record| std::cmp::Reverse(record.created_at));
    let emergencies = records
        .iter()
        .map(Emergency::admin_view)
        .collect::<Vec<EmergencyView>>();
    Json(EmergencyListResponse { emergencies }).into_response()
}

async fn find_emergency<DB: DatabaseBackend>(
    db: DB,
    id: i64,
) -> cot::Result<Result<Emergency, ApiError>> {
    let Some(record) = query!(Emergency, $id == id).get(db).await? else {
        return Ok(Err(ApiError::not_found(
            "No existe una emergencia con ese identificador.",
        )));
    };
    Ok(Ok(record))
}

pub async fn update_emergency(
    db: Database,
    session: ApiSession,
    Path(id): Path<i64>,
    Json(request): Json<UpdateEmergencyRequest>,
) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let mut record = match find_emergency(&db, id).await? {
        Ok(record) => record,
        Err(error) => return error.into_response(),
    };

    if let Some(category) = request.category.as_deref() {
        let Some(parsed) = EmergencyCategory::parse(category.trim()) else {
            return invalid_category_error().into_response();
        };
        parsed.as_str().clone_into(&mut record.category);
    }
    if let Some(help_type) = request.help_type.as_deref() {
        let Some(parsed) = EmergencyHelpType::parse(help_type.trim()) else {
            return invalid_help_type_error().into_response();
        };
        parsed.as_str().clone_into(&mut record.help_type);
    }
    if let Some(title) = request.title.as_deref() {
        let title = title.trim().to_owned();
        if let Err(message) = validate_title(&title) {
            return ApiError::bad_request(message).into_response();
        }
        record.title = title;
    }
    if let Some(address) = request.address.as_deref() {
        let address = address.trim().to_owned();
        if let Err(message) = validate_address(&address) {
            return ApiError::bad_request(message).into_response();
        }
        record.address = address;
    }
    if let Some(latitude) = request.latitude {
        if let Err(message) = validate_latitude(latitude) {
            return ApiError::bad_request(message).into_response();
        }
        record.latitude = latitude;
    }
    if let Some(longitude) = request.longitude {
        if let Err(message) = validate_longitude(longitude) {
            return ApiError::bad_request(message).into_response();
        }
        record.longitude = longitude;
    }

    if request.latitude.is_some() || request.longitude.is_some() {
        record.macrosector =
            crate::macrosectores::locate_id(record.longitude, record.latitude)?;
    }

    record.updated_at = Utc::now().naive_utc();
    record.save(&db).await?;
    Json(record.admin_view()).into_response()
}

pub async fn update_emergency_state(
    db: Database,
    session: ApiSession,
    Path(id): Path<i64>,
    Json(request): Json<UpdateEmergencyStateRequest>,
) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let Some(state) = EmergencyState::parse(request.state.trim()) else {
        return invalid_state_error().into_response();
    };

    let mut record = match find_emergency(&db, id).await? {
        Ok(record) => record,
        Err(error) => return error.into_response(),
    };
    state.as_str().clone_into(&mut record.state);
    record.updated_at = Utc::now().naive_utc();
    record.save(&db).await?;
    Json(record.admin_view()).into_response()
}

pub async fn lookup_emergency(
    db: Database,
    UrlQuery(query): UrlQuery<LookupQuery>,
) -> cot::Result<Response> {
    let code = normalize_code(&query.code);
    if code.is_empty() {
        return ApiError::not_found("No existe una emergencia con ese código.").into_response();
    }

    let Some(record) = query!(Emergency, $code == code).get(&db).await? else {
        return ApiError::not_found("No existe una emergencia con ese código.").into_response();
    };
    Json(record.public_view()).into_response()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{
        contains_long_digit_run, contains_rut_like, generate_emergency_code, normalize_code,
        validate_address, validate_latitude, validate_longitude, validate_title,
    };
    use crate::models::{EmergencyCategory, EmergencyHelpType, EmergencyState};

    const CROCKFORD: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

    #[test]
    fn generated_code_has_expected_shape() {
        let code = generate_emergency_code();
        assert!(code.starts_with("TMO-"));
        assert_eq!(code.len(), 13);
        for (index, character) in code.chars().enumerate() {
            if index == 3 || index == 8 {
                assert_eq!(character, '-');
            } else if index > 3 {
                assert!(CROCKFORD.contains(character));
            }
        }
    }

    #[test]
    fn generated_codes_are_unique() {
        let mut seen = HashSet::new();
        for _ in 0..500 {
            let code = generate_emergency_code();
            assert!(seen.insert(code));
        }
    }

    #[test]
    fn code_normalization() {
        assert_eq!(normalize_code("TMO-X7K2-Q9P4"), "TMO-X7K2-Q9P4");
        assert_eq!(normalize_code("tmo-x7k2-q9p4"), "TMO-X7K2-Q9P4");
        assert_eq!(normalize_code("tmo x7k2 q9p4"), "TMO-X7K2-Q9P4");
        assert_eq!(normalize_code("  tmo-X7K2-Q9P4  "), "TMO-X7K2-Q9P4");
        assert_eq!(normalize_code("TM-OX7K2Q9P4"), "TMO-X7K2-Q9P4");
        assert_eq!(normalize_code(""), "");
    }

    #[test]
    fn title_rules() {
        assert!(validate_title("Incendio calle Prat").is_ok());
        assert!(validate_title("AB").is_err());
        assert!(validate_title(&"a".repeat(121)).is_err());
        assert!(validate_title("Caso 12.345.678-9").is_err());
        assert!(validate_title("Contacto +56912345678").is_err());
        assert!(validate_title("Año 2026 sector 4").is_ok());
    }

    #[test]
    fn rut_like_detection() {
        assert!(contains_rut_like("hola 12345678-9 mundo"));
        assert!(contains_rut_like("rut 1-9"));
        assert!(!contains_rut_like("Incendio calle Prat"));
        assert!(!contains_rut_like("sector 4 - norte"));
    }

    #[test]
    fn long_digit_runs() {
        assert!(contains_long_digit_run("llama al 987654321"));
        assert!(!contains_long_digit_run("sector 4, casa 12"));
    }

    #[test]
    fn address_rules() {
        assert!(validate_address("Prat 123, Temuco").is_ok());
        assert!(validate_address("AB").is_err());
        assert!(validate_address(&"a".repeat(201)).is_err());
    }

    #[test]
    fn coordinate_rules() {
        assert!(validate_latitude(-33.456).is_ok());
        assert!(validate_latitude(90.0).is_ok());
        assert!(validate_latitude(-90.0).is_ok());
        assert!(validate_latitude(90.001).is_err());
        assert!(validate_latitude(f64::NAN).is_err());
        assert!(validate_latitude(f64::INFINITY).is_err());
        assert!(validate_longitude(-70.648).is_ok());
        assert!(validate_longitude(180.0).is_ok());
        assert!(validate_longitude(-180.0).is_ok());
        assert!(validate_longitude(180.001).is_err());
        assert!(validate_longitude(f64::NAN).is_err());
        assert!(validate_longitude(f64::NEG_INFINITY).is_err());
    }

    #[test]
    fn taxonomy_round_trip() {
        for value in ["incendio", "terremoto", "inundacion", "temporal", "otro"] {
            let parsed = EmergencyCategory::parse(value);
            assert!(parsed.is_some());
        }
        assert_eq!(EmergencyCategory::parse("volcan"), None);
        for value in [
            "alimentos",
            "higiene",
            "abrigo",
            "dinero",
            "materiales",
            "otro",
        ] {
            let parsed = EmergencyHelpType::parse(value);
            assert!(parsed.is_some());
        }
        assert_eq!(EmergencyHelpType::parse("juguetes"), None);
        for value in ["recibida", "en_proceso", "entregada"] {
            let parsed = EmergencyState::parse(value);
            assert!(parsed.is_some());
        }
        assert_eq!(EmergencyState::parse("archivada"), None);
    }
}
