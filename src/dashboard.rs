//! Admin dashboard aggregation for the operational indicators screen.
//!
//! One request window drives both domains: requests are filtered by
//! `created_at`, deliveries by their ledger timestamp. The territorial
//! ranking is always citywide; every other section follows the sector filter.

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Months, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};
use chrono_tz::{America::Santiago, Tz};
use cot::db::{Database, Model};
use cot::json::Json;
use cot::request::extractors::UrlQuery;
use cot::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::api::{ApiError, ApiSession, require_admin};
use crate::macrosectores::{self, Macrosector};
use crate::models::{
    CATEGORY_INCENDIO, CATEGORY_INUNDACION, CATEGORY_OTRO, CATEGORY_TERREMOTO, CATEGORY_TEMPORAL,
    Emergency, HELP_ABRIGO, HELP_ALIMENTOS, HELP_DINERO, HELP_HIGIENE, HELP_MATERIALES, HELP_OTRO,
    MoneyMovement, MoneyReason, REASON_ENTREGA, STATE_EN_PROCESO, STATE_ENTREGADA, STATE_RECIBIDA,
    StockMovement,
};

const TIMEZONE: &str = "America/Santiago";
const DEFAULT_MONTHS: u32 = 12;
const MAX_MONTHS: u32 = 12;

const HELP_ORDER: [&str; 6] = [
    HELP_ALIMENTOS,
    HELP_HIGIENE,
    HELP_ABRIGO,
    HELP_DINERO,
    HELP_MATERIALES,
    HELP_OTRO,
];

const CATEGORY_ORDER: [&str; 5] = [
    CATEGORY_INCENDIO,
    CATEGORY_TERREMOTO,
    CATEGORY_INUNDACION,
    CATEGORY_TEMPORAL,
    CATEGORY_OTRO,
];

const STATE_ORDER: [&str; 3] = [STATE_RECIBIDA, STATE_EN_PROCESO, STATE_ENTREGADA];

#[derive(Debug, Deserialize)]
pub struct DashboardQuery {
    pub months: Option<String>,
    pub sector: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DashboardResponse {
    pub meta: Meta,
    pub totals: Totals,
    pub by_need: Vec<NeedRow>,
    pub by_category: Vec<CategoryRow>,
    pub by_delivery_need: Vec<DeliveryNeedRow>,
    pub by_sector: Vec<SectorRow>,
    pub status: Vec<StatusRow>,
    pub monthly: Vec<MonthRow>,
    pub daily: Vec<DailyRow>,
    pub heatmap: Heatmap,
    pub coverage: Coverage,
}

#[derive(Debug, Serialize)]
pub struct Meta {
    pub generated_at: String,
    pub timezone: &'static str,
    pub months: u32,
    pub period: Period,
    pub sector: Option<String>,
    pub sector_label: String,
    pub ranking_scope: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Period {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
pub struct Totals {
    pub requests: usize,
    pub delivered: usize,
    pub product_units: i64,
    pub product_deliveries: usize,
    pub money_deliveries: usize,
    pub delivered_units: i64,
    pub amount_clp: i64,
}

#[derive(Debug, Serialize)]
pub struct NeedRow {
    pub help_type: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct CategoryRow {
    pub category: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct DeliveryNeedRow {
    pub help_type: String,
    pub product_units: i64,
    pub product_deliveries: usize,
    pub money_deliveries: usize,
    pub delivered_units: i64,
    pub amount_clp: i64,
}

#[derive(Debug, Serialize)]
pub struct SectorRow {
    pub macrosector: Option<String>,
    pub name: String,
    pub count: usize,
    pub product_units: i64,
    pub product_deliveries: usize,
    pub money_deliveries: usize,
    pub delivered_units: i64,
    pub amount_clp: i64,
}

#[derive(Debug, Serialize)]
pub struct StatusRow {
    pub state: &'static str,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct MonthRow {
    pub month: String,
    pub requests: usize,
}

#[derive(Debug, Serialize)]
pub struct DailyRow {
    pub date: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct Heatmap {
    pub hours: Vec<u32>,
    pub rows: Vec<HeatRow>,
}

#[derive(Debug, Serialize)]
pub struct HeatRow {
    pub weekday: u32,
    pub cells: Vec<HeatCell>,
}

#[derive(Debug, Serialize)]
pub struct HeatCell {
    pub hour: u32,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct Coverage {
    pub located: usize,
    pub unlocated: usize,
}

#[derive(Debug, Default, Clone)]
struct DeliveryTotals {
    product_units: i64,
    product_deliveries: usize,
    money_deliveries: usize,
    amount_clp: i64,
}

impl DeliveryTotals {
    const fn add_product(&mut self, units: i64) {
        self.product_units = self.product_units.saturating_add(units);
        self.product_deliveries = self.product_deliveries.saturating_add(1);
    }

    const fn add_money(&mut self, amount_clp: i64) {
        self.money_deliveries = self.money_deliveries.saturating_add(1);
        self.amount_clp = self.amount_clp.saturating_add(amount_clp);
    }

    fn delivered_units(&self) -> i64 {
        self.product_units.saturating_add(
            i64::try_from(self.money_deliveries).unwrap_or(i64::MAX),
        )
    }
}

#[derive(Debug, Default, Clone)]
struct SectorTotals {
    count: usize,
    delivery: DeliveryTotals,
}

struct Window {
    months: u32,
    from_utc: NaiveDateTime,
    to_utc: NaiveDateTime,
    from_label: String,
    to_label: String,
    month_keys: Vec<String>,
}

fn parse_months(raw: Option<&str>) -> Result<u32, ApiError> {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(DEFAULT_MONTHS);
    };
    let months = value
        .parse::<u32>()
        .map_err(|_| ApiError::bad_request("El periodo debe ser un número de meses entre 1 y 12."))?;
    if !(1..=MAX_MONTHS).contains(&months) {
        return Err(ApiError::bad_request(
            "El periodo debe ser un número de meses entre 1 y 12.",
        ));
    }
    Ok(months)
}

fn resolve_sector(
    raw: Option<&str>,
    sectors: &[Macrosector],
) -> Result<Option<String>, ApiError> {
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let canonical = match value {
        "costanera" => "costanera-del-cautin",
        other => other,
    };
    if sectors
        .iter()
        .any(|sector| sector.id.as_str() == canonical)
    {
        Ok(Some(canonical.to_owned()))
    } else {
        Err(ApiError::bad_request(
            "El macrosector indicado no existe.",
        ))
    }
}

fn build_window(months: u32, now_utc: NaiveDateTime) -> Result<Window, ApiError> {
    let now_local = Santiago.from_utc_datetime(&now_utc);
    let current_start = NaiveDate::from_ymd_opt(now_local.year(), now_local.month(), 1)
        .ok_or_else(|| ApiError::bad_request("No se pudo resolver el periodo."))?;
    let start_date = current_start
        .checked_sub_months(Months::new(months.saturating_sub(1)))
        .ok_or_else(|| ApiError::bad_request("No se pudo resolver el periodo."))?;
    let start_naive = start_date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| ApiError::bad_request("No se pudo resolver el periodo."))?;
    let start_local = Santiago
        .from_local_datetime(&start_naive)
        .earliest()
        .ok_or_else(|| ApiError::bad_request("No se pudo resolver el periodo."))?;

    let mut month_keys = Vec::new();
    let mut cursor = start_date;
    loop {
        month_keys.push(cursor.format("%Y-%m").to_string());
        if cursor.year() == current_start.year() && cursor.month() == current_start.month() {
            break;
        }
        cursor = cursor
            .checked_add_months(Months::new(1))
            .ok_or_else(|| ApiError::bad_request("No se pudo resolver el periodo."))?;
    }

    Ok(Window {
        months,
        from_utc: start_local.naive_utc(),
        to_utc: now_utc,
        from_label: start_date.format("%Y-%m-%d").to_string(),
        to_label: now_local.date_naive().format("%Y-%m-%d").to_string(),
        month_keys,
    })
}

fn in_window(value: NaiveDateTime, from: NaiveDateTime, to: NaiveDateTime) -> bool {
    value >= from && value <= to
}

fn sector_matches(filter: Option<&str>, macrosector: Option<&str>) -> bool {
    filter.is_none_or(|sector| macrosector == Some(sector))
}

fn local_of(value: NaiveDateTime) -> DateTime<Tz> {
    Santiago.from_utc_datetime(&value)
}

fn sector_name(sector: Option<&str>, names: &HashMap<String, String>) -> String {
    sector.map_or_else(
        || "Sin sector".to_owned(),
        |id| names.get(id).cloned().unwrap_or_else(|| id.to_owned()),
    )
}

#[allow(clippy::too_many_lines)] // one pass over requests and both ledgers
async fn aggregate(
    db: &Database,
    window: &Window,
    sector: Option<&str>,
    sectors: &[Macrosector],
) -> cot::Result<DashboardResponse> {
    let emergencies = Emergency::objects().all(db).await?;
    let stock_movements = StockMovement::objects().all(db).await?;
    let money_movements = MoneyMovement::objects().all(db).await?;

    let emergency_by_code: HashMap<&str, &Emergency> = emergencies
        .iter()
        .map(|emergency| (emergency.code.as_str(), emergency))
        .collect();
    let sector_names: HashMap<String, String> = sectors
        .iter()
        .map(|sector| (sector.id.clone(), sector.name.clone()))
        .collect();

    let scoped_requests: Vec<&Emergency> = emergencies
        .iter()
        .filter(|emergency| {
            in_window(emergency.created_at, window.from_utc, window.to_utc)
                && sector_matches(sector, emergency.macrosector.as_deref())
        })
        .collect();

    let mut need_counts: HashMap<&'static str, usize> = HashMap::new();
    let mut category_counts: HashMap<&'static str, usize> = HashMap::new();
    let mut state_counts: HashMap<&'static str, usize> = HashMap::new();
    let mut month_counts: HashMap<String, usize> = HashMap::new();
    let mut daily_counts: HashMap<String, usize> = HashMap::new();
    let mut heat_counts: HashMap<(u32, u32), usize> = HashMap::new();
    let mut delivered = 0_usize;
    let mut located = 0_usize;
    let mut unlocated = 0_usize;

    for emergency in &scoped_requests {
        let help_type = emergency.help_type().as_str();
        let category = emergency.category().as_str();
        let state = emergency.state().as_str();

        let need_entry = need_counts.entry(help_type).or_insert(0);
        *need_entry = need_entry.saturating_add(1);
        let category_entry = category_counts.entry(category).or_insert(0);
        *category_entry = category_entry.saturating_add(1);
        let state_entry = state_counts.entry(state).or_insert(0);
        *state_entry = state_entry.saturating_add(1);
        if state == STATE_ENTREGADA {
            delivered = delivered.saturating_add(1);
        }

        if emergency.macrosector.is_some() {
            located = located.saturating_add(1);
        } else {
            unlocated = unlocated.saturating_add(1);
        }

        let local = local_of(emergency.created_at);
        let month_key = local.format("%Y-%m").to_string();
        let month_entry = month_counts.entry(month_key).or_insert(0);
        *month_entry = month_entry.saturating_add(1);

        let day_key = local.date_naive().format("%Y-%m-%d").to_string();
        let day_entry = daily_counts.entry(day_key).or_insert(0);
        *day_entry = day_entry.saturating_add(1);

        let heat_key = (local.weekday().num_days_from_monday(), local.hour());
        let heat_entry = heat_counts.entry(heat_key).or_insert(0);
        *heat_entry = heat_entry.saturating_add(1);
    }

    let mut scoped_delivery = DeliveryTotals::default();
    let mut delivery_by_need: HashMap<&'static str, DeliveryTotals> = HashMap::new();

    for movement in &stock_movements {
        if movement.reason != REASON_ENTREGA
            || !in_window(movement.created_at, window.from_utc, window.to_utc)
        {
            continue;
        }
        let Some(code) = movement.emergency_code.as_deref() else {
            continue;
        };
        let Some(emergency) = emergency_by_code.get(code) else {
            continue;
        };
        if !sector_matches(sector, emergency.macrosector.as_deref()) {
            continue;
        }
        let Some(units) = movement.delta.checked_neg() else {
            continue;
        };
        if units <= 0 {
            continue;
        }
        scoped_delivery.add_product(units);
        let entry = delivery_by_need
            .entry(emergency.help_type().as_str())
            .or_default();
        entry.add_product(units);
    }

    for movement in &money_movements {
        if MoneyReason::parse(&movement.reason) != Some(MoneyReason::Entrega)
            || !in_window(movement.created_at, window.from_utc, window.to_utc)
            || movement.amount_clp <= 0
        {
            continue;
        }
        let Some(emergency) = emergency_by_code.get(movement.emergency_code.as_str()) else {
            continue;
        };
        if !sector_matches(sector, emergency.macrosector.as_deref()) {
            continue;
        }
        scoped_delivery.add_money(movement.amount_clp);
        let entry = delivery_by_need
            .entry(emergency.help_type().as_str())
            .or_default();
        entry.add_money(movement.amount_clp);
    }

    let mut by_need: Vec<NeedRow> = HELP_ORDER
        .iter()
        .map(|help_type| NeedRow {
            help_type: (*help_type).to_owned(),
            count: need_counts.get(help_type).copied().unwrap_or(0),
        })
        .collect();
    by_need.sort_by_key(|row| std::cmp::Reverse(row.count));
    by_need.retain(|row| row.count > 0);

    let by_category: Vec<CategoryRow> = CATEGORY_ORDER
        .iter()
        .map(|category| CategoryRow {
            category: (*category).to_owned(),
            count: category_counts.get(category).copied().unwrap_or(0),
        })
        .collect();

    let mut by_delivery_need: Vec<DeliveryNeedRow> = HELP_ORDER
        .iter()
        .map(|help_type| {
            let totals = delivery_by_need.get(help_type).cloned().unwrap_or_default();
            DeliveryNeedRow {
                help_type: (*help_type).to_owned(),
                product_units: totals.product_units,
                product_deliveries: totals.product_deliveries,
                money_deliveries: totals.money_deliveries,
                delivered_units: totals.delivered_units(),
                amount_clp: totals.amount_clp,
            }
        })
        .collect();
    by_delivery_need.sort_by(|left, right| {
        right
            .product_units
            .cmp(&left.product_units)
            .then_with(|| right.money_deliveries.cmp(&left.money_deliveries))
    });
    by_delivery_need.retain(|row| {
        row.product_units > 0 || row.money_deliveries > 0 || row.amount_clp > 0
    });

    let status: Vec<StatusRow> = STATE_ORDER
        .iter()
        .map(|state| StatusRow {
            state,
            count: state_counts.get(state).copied().unwrap_or(0),
        })
        .collect();

    let monthly: Vec<MonthRow> = window
        .month_keys
        .iter()
        .map(|month| MonthRow {
            month: month.clone(),
            requests: month_counts.get(month).copied().unwrap_or(0),
        })
        .collect();

    let mut daily: Vec<DailyRow> = daily_counts
        .into_iter()
        .map(|(date, count)| DailyRow { date, count })
        .collect();
    daily.sort_by(|left, right| left.date.cmp(&right.date));

    let hours: Vec<u32> = (0_u32..24).collect();
    let heatmap_rows: Vec<HeatRow> = (0_u32..7)
        .map(|weekday| HeatRow {
            weekday,
            cells: hours
                .iter()
                .map(|hour| HeatCell {
                    hour: *hour,
                    count: heat_counts
                        .get(&(weekday, *hour))
                        .copied()
                        .unwrap_or(0),
                })
                .collect(),
        })
        .collect();

    let mut sector_totals: HashMap<Option<String>, SectorTotals> = HashMap::new();
    for sector in sectors {
        sector_totals.insert(Some(sector.id.clone()), SectorTotals::default());
    }
    sector_totals.insert(None, SectorTotals::default());

    for emergency in &emergencies {
        if !in_window(emergency.created_at, window.from_utc, window.to_utc) {
            continue;
        }
        let key = if sector_totals.contains_key(&emergency.macrosector) {
            emergency.macrosector.clone()
        } else {
            None
        };
        if let Some(totals) = sector_totals.get_mut(&key) {
            totals.count = totals.count.saturating_add(1);
        }
    }

    for movement in &stock_movements {
        if movement.reason != REASON_ENTREGA
            || !in_window(movement.created_at, window.from_utc, window.to_utc)
        {
            continue;
        }
        let Some(code) = movement.emergency_code.as_deref() else {
            continue;
        };
        let Some(emergency) = emergency_by_code.get(code) else {
            continue;
        };
        let Some(units) = movement.delta.checked_neg() else {
            continue;
        };
        if units <= 0 {
            continue;
        }
        let key = if sector_totals.contains_key(&emergency.macrosector) {
            emergency.macrosector.clone()
        } else {
            None
        };
        if let Some(totals) = sector_totals.get_mut(&key) {
            totals.delivery.add_product(units);
        }
    }

    for movement in &money_movements {
        if MoneyReason::parse(&movement.reason) != Some(MoneyReason::Entrega)
            || !in_window(movement.created_at, window.from_utc, window.to_utc)
            || movement.amount_clp <= 0
        {
            continue;
        }
        let Some(emergency) = emergency_by_code.get(movement.emergency_code.as_str()) else {
            continue;
        };
        let key = if sector_totals.contains_key(&emergency.macrosector) {
            emergency.macrosector.clone()
        } else {
            None
        };
        if let Some(totals) = sector_totals.get_mut(&key) {
            totals.delivery.add_money(movement.amount_clp);
        }
    }

    let mut by_sector: Vec<SectorRow> = sector_totals
        .into_iter()
        .map(|(macrosector, totals)| SectorRow {
            name: sector_name(macrosector.as_deref(), &sector_names),
            macrosector,
            count: totals.count,
            product_units: totals.delivery.product_units,
            product_deliveries: totals.delivery.product_deliveries,
            money_deliveries: totals.delivery.money_deliveries,
            delivered_units: totals.delivery.delivered_units(),
            amount_clp: totals.delivery.amount_clp,
        })
        .collect();
    by_sector.sort_by(|left, right| {
        match (left.macrosector.is_none(), right.macrosector.is_none()) {
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => right.count.cmp(&left.count),
        }
    });

    let sector_label = sector.map_or_else(
        || "Ciudad".to_owned(),
        |id| {
            sector_names
                .get(id)
                .cloned()
                .unwrap_or_else(|| id.to_owned())
        },
    );

    Ok(DashboardResponse {
        meta: Meta {
            generated_at: format!("{}Z", Utc::now().naive_utc().format("%Y-%m-%dT%H:%M:%S")),
            timezone: TIMEZONE,
            months: window.months,
            period: Period {
                from: window.from_label.clone(),
                to: window.to_label.clone(),
            },
            sector: sector.map(str::to_owned),
            sector_label,
            ranking_scope: "city",
        },
        totals: Totals {
            requests: scoped_requests.len(),
            delivered,
            product_units: scoped_delivery.product_units,
            product_deliveries: scoped_delivery.product_deliveries,
            money_deliveries: scoped_delivery.money_deliveries,
            delivered_units: scoped_delivery.delivered_units(),
            amount_clp: scoped_delivery.amount_clp,
        },
        by_need,
        by_category,
        by_delivery_need,
        by_sector,
        status,
        monthly,
        daily,
        heatmap: Heatmap {
            hours,
            rows: heatmap_rows,
        },
        coverage: Coverage {
            located,
            unlocated,
        },
    })
}

pub async fn dashboard(
    db: Database,
    session: ApiSession,
    UrlQuery(query): UrlQuery<DashboardQuery>,
) -> cot::Result<Response> {
    if let Err(error) = require_admin(&session) {
        return error.into_response();
    }

    let months = match parse_months(query.months.as_deref()) {
        Ok(months) => months,
        Err(error) => return error.into_response(),
    };
    let sectors = macrosectores::all_sectors()?;
    let sector = match resolve_sector(query.sector.as_deref(), &sectors) {
        Ok(sector) => sector,
        Err(error) => return error.into_response(),
    };
    let window = match build_window(months, Utc::now().naive_utc()) {
        Ok(window) => window,
        Err(error) => return error.into_response(),
    };
    let response = aggregate(&db, &window, sector.as_deref(), &sectors).await?;
    Json(response).into_response()
}

#[cfg(test)]
#[allow(clippy::panic_in_result_fn)] // assertions are the point of tests
mod tests {
    use chrono::{TimeZone, Timelike};

    use super::{build_window, local_of, parse_months, resolve_sector};
    use crate::macrosectores;

    fn test_error(message: &str) -> cot::Error {
        cot::Error::internal(std::io::Error::other(message))
    }

    #[test]
    fn months_parse_and_validate() -> cot::Result<()> {
        assert_eq!(parse_months(None).map_err(|_| test_error("default"))?, 12);
        assert_eq!(parse_months(Some("3")).map_err(|_| test_error("three"))?, 3);
        assert!(parse_months(Some("0")).is_err());
        assert!(parse_months(Some("13")).is_err());
        assert!(parse_months(Some("abc")).is_err());
        Ok(())
    }

    #[test]
    fn window_has_dense_month_keys() -> cot::Result<()> {
        let now = chrono::Utc
            .with_ymd_and_hms(2026, 11, 25, 14, 3, 0)
            .single()
            .ok_or_else(|| test_error("bad test date"))?
            .naive_utc();
        let window = build_window(3, now).map_err(|_| test_error("window"))?;
        assert_eq!(window.month_keys, vec!["2026-09", "2026-10", "2026-11"]);
        assert_eq!(window.from_label, "2026-09-01");
        Ok(())
    }

    #[test]
    fn local_time_observes_chilean_dst() -> cot::Result<()> {
        let summer = chrono::Utc
            .with_ymd_and_hms(2026, 1, 15, 12, 0, 0)
            .single()
            .ok_or_else(|| test_error("bad summer date"))?
            .naive_utc();
        let winter = chrono::Utc
            .with_ymd_and_hms(2026, 7, 15, 12, 0, 0)
            .single()
            .ok_or_else(|| test_error("bad winter date"))?
            .naive_utc();
        assert_eq!(local_of(summer).hour(), 9);
        assert_eq!(local_of(winter).hour(), 8);
        Ok(())
    }

    #[test]
    fn sector_alias_and_rejection() -> cot::Result<()> {
        let sectors = macrosectores::all_sectors()?;
        assert_eq!(
            resolve_sector(None, sectors.as_slice()).map_err(|_| test_error("city"))?,
            None
        );
        assert_eq!(
            resolve_sector(Some("costanera"), sectors.as_slice())
                .map_err(|_| test_error("alias"))?,
            Some("costanera-del-cautin".to_owned())
        );
        assert!(resolve_sector(Some("rural"), sectors.as_slice()).is_err());
        Ok(())
    }
}
