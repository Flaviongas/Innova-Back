use chrono::NaiveDateTime;
use cot::db::{Auto, model};
use serde::{Deserialize, Serialize};

/// Stored values for [`UserProfile::role`].
pub const ROLE_ADMIN: &str = "admin";
pub const ROLE_USER: &str = "user";

/// Application-level data attached to an authentication user.
///
/// Cot's [`DatabaseUser`](cot::auth::db::DatabaseUser) only stores the
/// username and the password hash. Everything the municipal system needs to
/// know about a person (role, display name, whether the account is enabled)
/// lives here, linked by the authentication user ID.
#[derive(Debug, Clone)]
#[model]
pub struct UserProfile {
    #[model(primary_key)]
    pub id: Auto<i64>,
    #[model(unique)]
    pub user_id: i64,
    /// One of [`ROLE_ADMIN`] or [`ROLE_USER`].
    pub role: String,
    pub display_name: String,
    /// Disabled accounts can authenticate against the password backend but are
    /// refused by the application guards.
    pub active: bool,
    pub created_at: NaiveDateTime,
}

/// Type-safe view over [`UserProfile::role`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    User,
}

impl Role {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn from_db(value: &str) -> Self {
        if value == ROLE_ADMIN {
            Self::Admin
        } else {
            Self::User
        }
    }

    // `no_panic` rejects const functions, so this cannot be `const`.
    #[allow(clippy::missing_const_for_fn)]
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Admin => ROLE_ADMIN,
            Self::User => ROLE_USER,
        }
    }
}

impl UserProfile {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn role(&self) -> Role {
        Role::from_db(&self.role)
    }

    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn is_admin(&self) -> bool {
        self.role() == Role::Admin
    }
}

/// Opaque bearer token used by API clients.
///
/// Only the hash is stored, so a database leak does not expose usable tokens.
#[derive(Debug, Clone)]
#[model]
pub struct ApiToken {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub user_id: i64,
    #[model(unique)]
    pub token_hash: String,
    pub created_at: NaiveDateTime,
}

/// Stored values for [`Emergency::category`].
pub const CATEGORY_INCENDIO: &str = "incendio";
pub const CATEGORY_TERREMOTO: &str = "terremoto";
pub const CATEGORY_INUNDACION: &str = "inundacion";
pub const CATEGORY_TEMPORAL: &str = "temporal";
pub const CATEGORY_OTRO: &str = "otro";

/// Stored values for [`Emergency::help_type`].
pub const HELP_ALIMENTOS: &str = "alimentos";
pub const HELP_HIGIENE: &str = "higiene";
pub const HELP_ABRIGO: &str = "abrigo";
pub const HELP_DINERO: &str = "dinero";
pub const HELP_MATERIALES: &str = "materiales";
pub const HELP_OTRO: &str = "otro";

/// Stored values for [`Emergency::state`].
pub const STATE_RECIBIDA: &str = "recibida";
pub const STATE_EN_PROCESO: &str = "en_proceso";
pub const STATE_ENTREGADA: &str = "entregada";

/// Type-safe view over [`Emergency::category`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmergencyCategory {
    Incendio,
    Terremoto,
    Inundacion,
    Temporal,
    Otro,
}

impl EmergencyCategory {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            CATEGORY_INCENDIO => Some(Self::Incendio),
            CATEGORY_TERREMOTO => Some(Self::Terremoto),
            CATEGORY_INUNDACION => Some(Self::Inundacion),
            CATEGORY_TEMPORAL => Some(Self::Temporal),
            CATEGORY_OTRO => Some(Self::Otro),
            _ => None,
        }
    }

    // `no_panic` rejects const functions, so this cannot be `const`.
    #[allow(clippy::missing_const_for_fn)]
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Incendio => CATEGORY_INCENDIO,
            Self::Terremoto => CATEGORY_TERREMOTO,
            Self::Inundacion => CATEGORY_INUNDACION,
            Self::Temporal => CATEGORY_TEMPORAL,
            Self::Otro => CATEGORY_OTRO,
        }
    }
}

/// Type-safe view over [`Emergency::help_type`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmergencyHelpType {
    Alimentos,
    Higiene,
    Abrigo,
    Dinero,
    Materiales,
    Otro,
}

impl EmergencyHelpType {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            HELP_ALIMENTOS => Some(Self::Alimentos),
            HELP_HIGIENE => Some(Self::Higiene),
            HELP_ABRIGO => Some(Self::Abrigo),
            HELP_DINERO => Some(Self::Dinero),
            HELP_MATERIALES => Some(Self::Materiales),
            HELP_OTRO => Some(Self::Otro),
            _ => None,
        }
    }

    // `no_panic` rejects const functions, so this cannot be `const`.
    #[allow(clippy::missing_const_for_fn)]
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Alimentos => HELP_ALIMENTOS,
            Self::Higiene => HELP_HIGIENE,
            Self::Abrigo => HELP_ABRIGO,
            Self::Dinero => HELP_DINERO,
            Self::Materiales => HELP_MATERIALES,
            Self::Otro => HELP_OTRO,
        }
    }
}

/// Type-safe view over [`Emergency::state`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmergencyState {
    Recibida,
    EnProceso,
    Entregada,
}

impl EmergencyState {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            STATE_RECIBIDA => Some(Self::Recibida),
            STATE_EN_PROCESO => Some(Self::EnProceso),
            STATE_ENTREGADA => Some(Self::Entregada),
            _ => None,
        }
    }

    // `no_panic` rejects const functions, so this cannot be `const`.
    #[allow(clippy::missing_const_for_fn)]
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recibida => STATE_RECIBIDA,
            Self::EnProceso => STATE_EN_PROCESO,
            Self::Entregada => STATE_ENTREGADA,
        }
    }
}

/// One municipal emergency event.
///
/// One record covers one event and one help type; a multi-need event is
/// represented as multiple records with distinct public codes. The address and
/// GPS coordinates locate the event for future macrosector inference and are
/// shown in the public lookup. No personal data is stored.
#[derive(Debug, Clone)]
#[model]
pub struct Emergency {
    #[model(primary_key)]
    pub id: Auto<i64>,
    #[model(unique)]
    pub code: String,
    /// One of the `CATEGORY_*` constants.
    pub category: String,
    /// One of the `HELP_*` constants.
    pub help_type: String,
    pub title: String,
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
    /// Derived macrosector id (see `macrosectores`), or `None` when the point
    /// falls outside all sectors. Assigned on create, re-derived only when
    /// coordinates change.
    pub macrosector: Option<String>,
    /// JSON array of [`DeliveredLine`] objects. Append-only.
    pub delivered: String,
    /// One of the `STATE_*` constants.
    pub state: String,
    /// The [`DatabaseUser`](cot::auth::db::DatabaseUser) id that created it.
    pub created_by: i64,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl Emergency {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn category(&self) -> EmergencyCategory {
        EmergencyCategory::parse(&self.category).unwrap_or(EmergencyCategory::Otro)
    }

    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn help_type(&self) -> EmergencyHelpType {
        EmergencyHelpType::parse(&self.help_type).unwrap_or(EmergencyHelpType::Otro)
    }

    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn state(&self) -> EmergencyState {
        EmergencyState::parse(&self.state).unwrap_or(EmergencyState::Recibida)
    }
}

/// Stored values for [`StockMovement::reason`].
pub const REASON_COMPRA: &str = "compra";
pub const REASON_ENTREGA: &str = "entrega";
pub const REASON_AJUSTE: &str = "ajuste";
pub const REASON_REGULARIZACION: &str = "regularizacion";

/// Type-safe view over [`StockMovement::reason`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockReason {
    Compra,
    Entrega,
    Ajuste,
    Regularizacion,
}

impl StockReason {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            REASON_COMPRA => Some(Self::Compra),
            REASON_ENTREGA => Some(Self::Entrega),
            REASON_AJUSTE => Some(Self::Ajuste),
            REASON_REGULARIZACION => Some(Self::Regularizacion),
            _ => None,
        }
    }

    // `no_panic` rejects const functions, so this cannot be `const`.
    #[allow(clippy::missing_const_for_fn)]
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compra => REASON_COMPRA,
            Self::Entrega => REASON_ENTREGA,
            Self::Ajuste => REASON_AJUSTE,
            Self::Regularizacion => REASON_REGULARIZACION,
        }
    }
}

/// One stock-keeping unit in the municipal warehouse.
///
/// `quantity` is the cached running total; the movement ledger is the source
/// of truth for audits. `active = false` retires an item without deleting its
/// history.
#[derive(Debug, Clone)]
#[model]
pub struct StockItem {
    #[model(primary_key)]
    pub id: Auto<i64>,
    #[model(unique)]
    pub name: String,
    pub unit: String,
    /// One of the `HELP_*` constants except [`HELP_DINERO`].
    pub category: String,
    pub quantity: i64,
    pub threshold: i64,
    pub active: bool,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl StockItem {
    #[must_use]
    pub const fn low_stock(&self) -> bool {
        self.quantity <= self.threshold
    }
}

/// One stock change. Insert-only: corrections are compensating movements.
#[derive(Debug, Clone)]
#[model]
pub struct StockMovement {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub item_id: i64,
    /// Positive for inbound, negative for outbound. Never zero.
    pub delta: i64,
    /// One of the `REASON_*` constants.
    pub reason: String,
    pub note: Option<String>,
    pub emergency_code: Option<String>,
    /// The [`DatabaseUser`](cot::auth::db::DatabaseUser) id that recorded it.
    pub created_by: i64,
    pub created_at: NaiveDateTime,
}

/// Stored values for [`MoneyMovement::reason`].
pub const MONEY_REASON_ENTREGA: &str = "entrega";
pub const MONEY_REASON_AJUSTE: &str = "ajuste";
pub const MONEY_REASON_REGULARIZACION: &str = "regularizacion";

/// Type-safe view over [`MoneyMovement::reason`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyReason {
    Entrega,
    Ajuste,
    Regularizacion,
}

impl MoneyReason {
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            MONEY_REASON_ENTREGA => Some(Self::Entrega),
            MONEY_REASON_AJUSTE => Some(Self::Ajuste),
            MONEY_REASON_REGULARIZACION => Some(Self::Regularizacion),
            _ => None,
        }
    }

    // `no_panic` rejects const functions, so this cannot be `const`.
    #[allow(clippy::missing_const_for_fn)]
    #[cfg_attr(not(debug_assertions), no_panic::no_panic)]
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Entrega => MONEY_REASON_ENTREGA,
            Self::Ajuste => MONEY_REASON_AJUSTE,
            Self::Regularizacion => MONEY_REASON_REGULARIZACION,
        }
    }
}

/// One cash-aid delivery. Insert-only: corrections use new rows.
#[derive(Debug, Clone)]
#[model]
pub struct MoneyMovement {
    #[model(primary_key)]
    pub id: Auto<i64>,
    /// The public emergency code the cash aid belongs to.
    pub emergency_code: String,
    /// Positive for delivered cash; the v1 API only writes positive rows.
    pub amount_clp: i64,
    /// One of the `MONEY_REASON_*` constants.
    pub reason: String,
    pub note: Option<String>,
    /// The [`DatabaseUser`](cot::auth::db::DatabaseUser) id that recorded it.
    pub created_by: i64,
    pub created_at: NaiveDateTime,
}

/// One handed-over line stored on the emergency record.
///
/// Embedded as JSON in [`Emergency::delivered`]; the per-line `entrega`
/// movements in the ledger are what actually move stock.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveredLine {
    pub item_id: i64,
    pub item: String,
    pub quantity: i64,
}

/// Public shape of a delivered line.
#[derive(Debug, Clone, Serialize)]
pub struct DeliveredLineView {
    pub item: String,
    pub quantity: i64,
}

#[cfg(test)]
mod tests {
    use super::{
        MONEY_REASON_AJUSTE, MONEY_REASON_ENTREGA, MONEY_REASON_REGULARIZACION, MoneyReason,
    };

    #[test]
    fn money_reason_round_trips() {
        for (value, expected) in [
            (MONEY_REASON_ENTREGA, MoneyReason::Entrega),
            (MONEY_REASON_AJUSTE, MoneyReason::Ajuste),
            (MONEY_REASON_REGULARIZACION, MoneyReason::Regularizacion),
        ] {
            assert_eq!(MoneyReason::parse(value), Some(expected));
            assert_eq!(expected.as_str(), value);
        }
        assert_eq!(MoneyReason::parse("otro"), None);
    }
}
