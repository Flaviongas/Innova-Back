//! Optional demo dataset, gated by the `INNOVA_SEED_DEMO` environment variable.
//!
//! Runs after the admin bootstrap in `App::init`, so an administrator always
//! exists to attribute rows to. Everything is inserted in a single
//! transaction and the whole seed is skipped when the marker emergency
//! already exists, making it safe to boot repeatedly with the flag set.

use chrono::Utc;
use cot::db::{Auto, Database, Model, Transaction, query};

use crate::models::{
    DeliveredLine, Emergency, EmergencyState, ROLE_ADMIN, REASON_COMPRA, REASON_ENTREGA,
    StockItem, StockMovement, UserProfile, HELP_ABRIGO, HELP_ALIMENTOS,
};

/// Marker that proves a previous seed run completed.
const SEED_MARKER_CODE: &str = "TMO-DEM0-AB12";

fn seed_enabled() -> bool {
    matches!(std::env::var("INNOVA_SEED_DEMO").as_deref(), Ok("1" | "true"))
}

fn internal_error(message: &str) -> cot::Error {
    cot::Error::internal(std::io::Error::other(message))
}

struct DemoItem {
    name: &'static str,
    unit: &'static str,
    category: &'static str,
    quantity: i64,
    threshold: i64,
}

const DEMO_ITEMS: [DemoItem; 3] = [
    DemoItem {
        name: "Colchoneta 1 plaza",
        unit: "unidad",
        category: HELP_ABRIGO,
        quantity: 50,
        threshold: 10,
    },
    DemoItem {
        name: "Arroz grado 2 saco 25kg",
        unit: "saco",
        category: HELP_ALIMENTOS,
        quantity: 100,
        threshold: 20,
    },
    DemoItem {
        name: "Frazada polar",
        unit: "unidad",
        category: HELP_ABRIGO,
        quantity: 2,
        threshold: 5,
    },
];

struct DemoDelivery {
    item_index: usize,
    quantity: i64,
}

struct DemoEmergency {
    code: &'static str,
    category: &'static str,
    help_type: &'static str,
    title: &'static str,
    address: &'static str,
    latitude: f64,
    longitude: f64,
    state: &'static str,
    deliveries: &'static [DemoDelivery],
}

const DEMO_EMERGENCIES: [DemoEmergency; 3] = [
    DemoEmergency {
        code: "TMO-DEM0-AB12",
        category: "incendio",
        help_type: HELP_ABRIGO,
        title: "Incendio calle Prat (demo)",
        address: "Prat 123, Temuco",
        latitude: -38.7397,
        longitude: -72.5901,
        state: "entregada",
        deliveries: &[DemoDelivery {
            item_index: 0,
            quantity: 4,
        }],
    },
    DemoEmergency {
        code: "TMO-DEM0-CD34",
        category: "temporal",
        help_type: HELP_ALIMENTOS,
        title: "Aniego sector Amanecer (demo)",
        address: "Calle Amanecer 456, Temuco",
        latitude: -38.7523,
        longitude: -72.6279,
        state: "en_proceso",
        deliveries: &[
            DemoDelivery {
                item_index: 1,
                quantity: 10,
            },
            DemoDelivery {
                item_index: 2,
                quantity: 1,
            },
        ],
    },
    DemoEmergency {
        code: "TMO-DEM0-EF56",
        category: "temporal",
        help_type: HELP_ABRIGO,
        title: "Caso costa sin sector (demo)",
        address: "Costa norte",
        latitude: -38.70,
        longitude: -73.30,
        state: "recibida",
        deliveries: &[],
    },
];

async fn seed_stock(
    transaction: &mut Transaction<'_>,
    author: i64,
    now: chrono::NaiveDateTime,
) -> cot::Result<Vec<(i64, String)>> {
    let mut item_ids = Vec::with_capacity(DEMO_ITEMS.len());
    for item in &DEMO_ITEMS {
        let mut record = StockItem {
            id: Auto::auto(),
            name: item.name.to_owned(),
            unit: item.unit.to_owned(),
            category: item.category.to_owned(),
            quantity: item.quantity,
            threshold: item.threshold,
            active: true,
            created_at: now,
            updated_at: now,
        };
        record.save(&mut *transaction).await?;
        let Auto::Fixed(id) = record.id else {
            return Err(internal_error("demo seed could not read back item id"));
        };
        let mut opening = StockMovement {
            id: Auto::auto(),
            item_id: id,
            delta: item.quantity,
            reason: REASON_COMPRA.to_owned(),
            note: Some("Stock inicial (demo)".to_owned()),
            emergency_code: None,
            created_by: author,
            created_at: now,
        };
        opening.save(&mut *transaction).await?;
        item_ids.push((id, item.name.to_owned()));
    }
    Ok(item_ids)
}

async fn seed_deliveries(
    transaction: &mut Transaction<'_>,
    author: i64,
    now: chrono::NaiveDateTime,
    item_ids: &[(i64, String)],
    emergency: &DemoEmergency,
) -> cot::Result<Vec<DeliveredLine>> {
    let mut delivered = Vec::new();
    for delivery in emergency.deliveries {
        let Some(entry) = item_ids.get(delivery.item_index) else {
            return Err(internal_error("demo seed references a missing item"));
        };
        let item_id = entry.0;
        let item_name = entry.1.clone();
        let Some(mut item) = query!(StockItem, $id == item_id).get(&mut *transaction).await?
        else {
            return Err(internal_error("demo seed lost a stock item"));
        };
        let Some(outbound) = delivery.quantity.checked_neg() else {
            return Err(internal_error("demo seed has an invalid quantity"));
        };
        let Some(next) = crate::stock::apply_delta(item.quantity, outbound) else {
            return Err(internal_error("demo seed overdraws stock"));
        };
        item.quantity = next;
        item.updated_at = now;
        item.save(&mut *transaction).await?;

        let mut movement = StockMovement {
            id: Auto::auto(),
            item_id,
            delta: outbound,
            reason: REASON_ENTREGA.to_owned(),
            note: None,
            emergency_code: Some(emergency.code.to_owned()),
            created_by: author,
            created_at: now,
        };
        movement.save(&mut *transaction).await?;

        delivered.push(DeliveredLine {
            item_id,
            item: item_name,
            quantity: delivery.quantity,
        });
    }
    Ok(delivered)
}

pub async fn seed_demo(db: &Database) -> cot::Result<()> {
    if !seed_enabled() {
        return Ok(());
    }

    let marker = SEED_MARKER_CODE.to_owned();
    if query!(Emergency, $code == marker).get(db).await?.is_some() {
        return Ok(());
    }

    let role = ROLE_ADMIN.to_owned();
    let Some(admin) = query!(UserProfile, $role == role).get(db).await? else {
        return Err(internal_error(
            "demo seed needs an administrator account; run App::init first",
        ));
    };
    let author = admin.user_id;

    let mut transaction = db.begin().await?;
    let now = Utc::now().naive_utc();

    let item_ids = seed_stock(&mut transaction, author, now).await?;

    for emergency in &DEMO_EMERGENCIES {
        let macrosector =
            crate::macrosectores::locate_id(emergency.longitude, emergency.latitude)?;
        let delivered = seed_deliveries(&mut transaction, author, now, &item_ids, emergency).await?;

        let state = EmergencyState::parse(emergency.state)
            .ok_or_else(|| internal_error("demo seed has an invalid state"))?;
        let mut record = Emergency {
            id: Auto::auto(),
            code: emergency.code.to_owned(),
            category: emergency.category.to_owned(),
            help_type: emergency.help_type.to_owned(),
            title: emergency.title.to_owned(),
            address: emergency.address.to_owned(),
            latitude: emergency.latitude,
            longitude: emergency.longitude,
            macrosector: macrosector.clone(),
            delivered: serde_json::to_string(&delivered)
                .map_err(|error| internal_error(&error.to_string()))?,
            state: state.as_str().to_owned(),
            created_by: author,
            created_at: now,
            updated_at: now,
        };
        record.save(&mut transaction).await?;
    }

    transaction.commit().await?;
    Ok(())
}
