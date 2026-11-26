//! Optional demo dataset, gated by the `INNOVA_SEED_DEMO` environment variable.
//!
//! Runs after the admin bootstrap in `App::init`, so an administrator always
//! exists to attribute rows to. Everything is inserted in a single
//! transaction and the whole seed is skipped when the marker emergency
//! already exists, making it safe to boot repeatedly with the flag set.

use chrono::Utc;
use cot::db::{Auto, Database, Model, Transaction, query};

use crate::models::{
    DeliveredLine, Emergency, EmergencyState, HELP_ABRIGO, HELP_ALIMENTOS, HELP_DINERO,
    HELP_HIGIENE, HELP_MATERIALES, HELP_OTRO, MONEY_REASON_ENTREGA, MoneyMovement, REASON_COMPRA,
    REASON_ENTREGA, ROLE_ADMIN, StockItem, StockMovement, UserProfile,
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

const DEMO_ITEMS: [DemoItem; 5] = [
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
    DemoItem {
        name: "Pañal desechable RN",
        unit: "paquete x8",
        category: HELP_HIGIENE,
        quantity: 60,
        threshold: 15,
    },
    DemoItem {
        name: "Plancha OSB 11mm",
        unit: "plancha",
        category: HELP_MATERIALES,
        quantity: 30,
        threshold: 8,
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
    /// Days before the seed run; spreads requests and deliveries over months.
    days_ago: i64,
    /// Cash delivered with this record; zero for non-cash records.
    money_clp: i64,
    deliveries: &'static [DemoDelivery],
}

const DEMO_EMERGENCIES: [DemoEmergency; 27] = [
    DemoEmergency {
        code: "TMO-DEM0-AB12",
        category: "incendio",
        help_type: HELP_ABRIGO,
        title: "Incendio calle Prat (demo)",
        address: "Prat 123, Temuco",
        latitude: -38.7397,
        longitude: -72.5901,
        state: "entregada",
        days_ago: 0,
        money_clp: 0,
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
        days_ago: 5,
        money_clp: 0,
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
        days_ago: 12,
        money_clp: 0,
        deliveries: &[],
    },
    DemoEmergency {
        code: "TMO-DEM0-GH78",
        category: "inundacion",
        help_type: HELP_HIGIENE,
        title: "Inundación pasaje El Carmen (demo)",
        address: "Pasaje El Carmen 210, Temuco",
        latitude: -38.7194,
        longitude: -72.6538,
        state: "en_proceso",
        days_ago: 20,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 3,
            quantity: 6,
        }],
    },
    DemoEmergency {
        code: "TMO-DEM0-JK90",
        category: "terremoto",
        help_type: HELP_MATERIALES,
        title: "Techumbre dañada sector Poniente (demo)",
        address: "Los Aromos 88, Temuco",
        latitude: -38.7391,
        longitude: -72.6299,
        state: "en_proceso",
        days_ago: 28,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 4,
            quantity: 2,
        }],
    },
    DemoEmergency {
        code: "TMO-DEM0-MN23",
        category: "incendio",
        help_type: HELP_DINERO,
        title: "Ayuda monetaria Pueblo Nuevo (demo)",
        address: "Villa Los Robles 12, Temuco",
        latitude: -38.7164,
        longitude: -72.5611,
        state: "en_proceso",
        days_ago: 35,
        money_clp: 180_000,
        deliveries: &[],
    },
    DemoEmergency {
        code: "TMO-DEM0-PQ45",
        category: "otro",
        help_type: HELP_OTRO,
        title: "Caso derivado Botrolhue (demo)",
        address: "Camino Botrolhue km 3",
        latitude: -38.7561,
        longitude: -72.7023,
        state: "recibida",
        days_ago: 42,
        money_clp: 0,
        deliveries: &[],
    },
    // Several cases in the same sector: Pedro de Valdivia.
    DemoEmergency {
        code: "TMO-PDV1-AA11",
        category: "incendio",
        help_type: HELP_ABRIGO,
        title: "Incendio pasaje Los Boldos (demo)",
        address: "Pasaje Los Boldos 45, Pedro de Valdivia",
        latitude: -38.7179,
        longitude: -72.6310,
        state: "entregada",
        days_ago: 50,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 0,
            quantity: 6,
        }],
    },
    DemoEmergency {
        code: "TMO-PDV1-BB12",
        category: "inundacion",
        help_type: HELP_HIGIENE,
        title: "Filtración calle Río Cautín (demo)",
        address: "Calle Río Cautín 210, Pedro de Valdivia",
        latitude: -38.6982,
        longitude: -72.6388,
        state: "en_proceso",
        days_ago: 57,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 3,
            quantity: 8,
        }],
    },
    DemoEmergency {
        code: "TMO-PDV1-CC13",
        category: "terremoto",
        help_type: HELP_MATERIALES,
        title: "Muro colapsado Av. Pedro de Valdivia (demo)",
        address: "Av. Pedro de Valdivia 1200, Temuco",
        latitude: -38.7166,
        longitude: -72.6281,
        state: "en_proceso",
        days_ago: 65,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 4,
            quantity: 4,
        }],
    },
    DemoEmergency {
        code: "TMO-PDV1-DD14",
        category: "temporal",
        help_type: HELP_ALIMENTOS,
        title: "Viento y lluvia sector escolar (demo)",
        address: "Pasaje El Maitén 78, Pedro de Valdivia",
        latitude: -38.7316,
        longitude: -72.6000,
        state: "entregada",
        days_ago: 72,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 1,
            quantity: 20,
        }],
    },
    DemoEmergency {
        code: "TMO-PDV1-EE15",
        category: "incendio",
        help_type: HELP_DINERO,
        title: "Ayuda monetaria vivienda dañada (demo)",
        address: "Calle Los Aromos 330, Pedro de Valdivia",
        latitude: -38.7212,
        longitude: -72.6083,
        state: "en_proceso",
        days_ago: 80,
        money_clp: 250_000,
        deliveries: &[],
    },
    DemoEmergency {
        code: "TMO-PDV1-FF16",
        category: "otro",
        help_type: HELP_ABRIGO,
        title: "Familia sin abrigo tras corte de luz (demo)",
        address: "Pasaje Las Encinas 19, Pedro de Valdivia",
        latitude: -38.6986,
        longitude: -72.6470,
        state: "recibida",
        days_ago: 88,
        money_clp: 0,
        deliveries: &[],
    },
    DemoEmergency {
        code: "TMO-PDV1-GG17",
        category: "temporal",
        help_type: HELP_ALIMENTOS,
        title: "Derivación Bomberos, once familiar (demo)",
        address: "Calle Volcán Osorno 55, Pedro de Valdivia",
        latitude: -38.7176,
        longitude: -72.6237,
        state: "recibida",
        days_ago: 95,
        money_clp: 0,
        deliveries: &[],
    },
    DemoEmergency {
        code: "TMO-PDV1-HH18",
        category: "inundacion",
        help_type: HELP_HIGIENE,
        title: "Aniego de aguas servidas (demo)",
        address: "Pasaje Los Canelos 8, Pedro de Valdivia",
        latitude: -38.7153,
        longitude: -72.6208,
        state: "entregada",
        days_ago: 103,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 3,
            quantity: 6,
        }],
    },
    // Labranza
    DemoEmergency {
        code: "TMO-BRZ1-AA21",
        category: "incendio",
        help_type: HELP_ABRIGO,
        title: "Incendio de vivienda en Labranza (demo)",
        address: "Sector Labranza, pasaje Los Nogales 12",
        latitude: -38.7643,
        longitude: -72.8048,
        state: "entregada",
        days_ago: 110,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 0,
            quantity: 5,
        }],
    },
    DemoEmergency {
        code: "TMO-BRZ1-BB22",
        category: "temporal",
        help_type: HELP_ALIMENTOS,
        title: "Aislamiento por temporal en Labranza (demo)",
        address: "Camino Labranza km 8",
        latitude: -38.7634,
        longitude: -72.8121,
        state: "recibida",
        days_ago: 118,
        money_clp: 0,
        deliveries: &[],
    },
    // Costanera del Cautín
    DemoEmergency {
        code: "TMO-CST1-CC23",
        category: "inundacion",
        help_type: HELP_HIGIENE,
        title: "Crece el Cautín, ribera norte (demo)",
        address: "Costanera del Cautín 140, Temuco",
        latitude: -38.7226,
        longitude: -72.5491,
        state: "en_proceso",
        days_ago: 125,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 3,
            quantity: 10,
        }],
    },
    DemoEmergency {
        code: "TMO-CST1-DD24",
        category: "terremoto",
        help_type: HELP_MATERIALES,
        title: "Daño estructural en costanera (demo)",
        address: "Pasaje Río Tolten 21, Temuco",
        latitude: -38.7276,
        longitude: -72.5658,
        state: "recibida",
        days_ago: 132,
        money_clp: 0,
        deliveries: &[],
    },
    // Ñielol
    DemoEmergency {
        code: "TMO-NEL1-EE25",
        category: "incendio",
        help_type: HELP_DINERO,
        title: "Ayuda monetaria ladera Ñielol (demo)",
        address: "Calle Mirador Ñielol 300, Temuco",
        latitude: -38.7075,
        longitude: -72.6035,
        state: "en_proceso",
        days_ago: 140,
        money_clp: 120_000,
        deliveries: &[],
    },
    DemoEmergency {
        code: "TMO-NEL1-FF26",
        category: "temporal",
        help_type: HELP_ABRIGO,
        title: "Voladura de techumbre en Ñielol (demo)",
        address: "Pasaje Los Coihues 47, Temuco",
        latitude: -38.7159,
        longitude: -72.6035,
        state: "en_proceso",
        days_ago: 147,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 2,
            quantity: 1,
        }],
    },
    // Amanecer
    DemoEmergency {
        code: "TMO-AMN1-GG27",
        category: "inundacion",
        help_type: HELP_ALIMENTOS,
        title: "Aniego calle Los Aromos (demo)",
        address: "Calle Los Aromos 900, Amanecer",
        latitude: -38.7558,
        longitude: -72.6394,
        state: "entregada",
        days_ago: 155,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 1,
            quantity: 15,
        }],
    },
    DemoEmergency {
        code: "TMO-AMN1-HH28",
        category: "otro",
        help_type: HELP_HIGIENE,
        title: "Derivación SENAPRED, higiene familiar (demo)",
        address: "Pasaje Las Lilas 33, Amanecer",
        latitude: -38.7537,
        longitude: -72.6128,
        state: "recibida",
        days_ago: 162,
        money_clp: 0,
        deliveries: &[],
    },
    // Centro
    DemoEmergency {
        code: "TMO-CNT1-JJ29",
        category: "incendio",
        help_type: HELP_ABRIGO,
        title: "Incendio local comercial centro (demo)",
        address: "Calle Claro Solar 455, Temuco",
        latitude: -38.7359,
        longitude: -72.6008,
        state: "entregada",
        days_ago: 170,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 0,
            quantity: 4,
        }],
    },
    DemoEmergency {
        code: "TMO-CNT1-KK30",
        category: "terremoto",
        help_type: HELP_MATERIALES,
        title: "Reparación de fachada centro (demo)",
        address: "Calle Manuel Montt 120, Temuco",
        latitude: -38.7376,
        longitude: -72.5819,
        state: "en_proceso",
        days_ago: 177,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 4,
            quantity: 6,
        }],
    },
    // Poniente
    DemoEmergency {
        code: "TMO-PNT1-MM31",
        category: "temporal",
        help_type: HELP_ALIMENTOS,
        title: "Corte de suministro sector poniente (demo)",
        address: "Calle Las Industrias 78, Poniente",
        latitude: -38.7355,
        longitude: -72.6207,
        state: "en_proceso",
        days_ago: 185,
        money_clp: 0,
        deliveries: &[DemoDelivery {
            item_index: 1,
            quantity: 12,
        }],
    },
    DemoEmergency {
        code: "TMO-PNT1-NN32",
        category: "otro",
        help_type: HELP_OTRO,
        title: "Caso social derivado, poniente (demo)",
        address: "Pasaje Los Cerezos 5, Poniente",
        latitude: -38.7536,
        longitude: -72.6583,
        state: "recibida",
        days_ago: 192,
        money_clp: 0,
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
    delivered_at: chrono::NaiveDateTime,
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
        item.updated_at = delivered_at;
        item.save(&mut *transaction).await?;

        let mut movement = StockMovement {
            id: Auto::auto(),
            item_id,
            delta: outbound,
            reason: REASON_ENTREGA.to_owned(),
            note: None,
            emergency_code: Some(emergency.code.to_owned()),
            created_by: author,
            created_at: delivered_at,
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
    let opening_at = now
        .checked_sub_signed(chrono::Duration::days(220))
        .unwrap_or(now);

    let item_ids = seed_stock(&mut transaction, author, opening_at).await?;

    for emergency in &DEMO_EMERGENCIES {
        let macrosector =
            crate::macrosectores::locate_id(emergency.longitude, emergency.latitude)?;
        let created_at = now
            .checked_sub_signed(chrono::Duration::days(emergency.days_ago))
            .unwrap_or(now);
        let delivered_at = if emergency.days_ago > 0 {
            created_at
                .checked_add_signed(chrono::Duration::days(1))
                .unwrap_or(created_at)
        } else {
            created_at
        };

        let delivered =
            seed_deliveries(&mut transaction, author, delivered_at, &item_ids, emergency).await?;

        if emergency.money_clp > 0 {
            let mut movement = MoneyMovement {
                id: Auto::auto(),
                emergency_code: emergency.code.to_owned(),
                amount_clp: emergency.money_clp,
                reason: MONEY_REASON_ENTREGA.to_owned(),
                note: Some("Ayuda monetaria (demo)".to_owned()),
                created_by: author,
                created_at: delivered_at,
            };
            movement.save(&mut transaction).await?;
        }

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
            created_at,
            updated_at: delivered_at,
        };
        record.save(&mut transaction).await?;
    }

    transaction.commit().await?;
    Ok(())
}
