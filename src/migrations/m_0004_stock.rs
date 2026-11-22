#![allow(clippy::all)]

//! Stock catalog, movement ledger and delivered lines on emergencies.

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;

impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "innova-back";
    const MIGRATION_NAME: &'static str = "m_0004_stock";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::create_model()
            .table_name(::cot::db::Identifier::new("innova_back__stock_item"))
            .fields(&[
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("id"),
                    <cot::db::Auto<i64> as ::cot::db::DatabaseField>::TYPE,
                )
                .auto()
                .primary_key(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("name"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                )
                .unique(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("unit"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("category"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("quantity"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("threshold"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("active"),
                    <bool as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("created_at"),
                    <chrono::NaiveDateTime as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("updated_at"),
                    <chrono::NaiveDateTime as ::cot::db::DatabaseField>::TYPE,
                ),
            ])
            .build(),
        ::cot::db::migrations::Operation::create_model()
            .table_name(::cot::db::Identifier::new("innova_back__stock_movement"))
            .fields(&[
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("id"),
                    <cot::db::Auto<i64> as ::cot::db::DatabaseField>::TYPE,
                )
                .auto()
                .primary_key(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("item_id"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("delta"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("reason"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("note"),
                    <Option<String> as ::cot::db::DatabaseField>::TYPE,
                )
                .null(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("emergency_code"),
                    <Option<String> as ::cot::db::DatabaseField>::TYPE,
                )
                .null(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("created_by"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("created_at"),
                    <chrono::NaiveDateTime as ::cot::db::DatabaseField>::TYPE,
                ),
            ])
            .build(),
        ::cot::db::migrations::Operation::add_field()
            .table_name(::cot::db::Identifier::new("innova_back__emergency"))
            .field(::cot::db::migrations::Field::new(
                ::cot::db::Identifier::new("delivered"),
                <String as ::cot::db::DatabaseField>::TYPE,
            ))
            .build(),
    ];
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _StockItem {
    #[model(primary_key)]
    id: cot::db::Auto<i64>,
    #[model(unique)]
    name: String,
    unit: String,
    category: String,
    quantity: i64,
    threshold: i64,
    active: bool,
    created_at: chrono::NaiveDateTime,
    updated_at: chrono::NaiveDateTime,
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _StockMovement {
    #[model(primary_key)]
    id: cot::db::Auto<i64>,
    item_id: i64,
    delta: i64,
    reason: String,
    note: Option<String>,
    emergency_code: Option<String>,
    created_by: i64,
    created_at: chrono::NaiveDateTime,
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _Emergency {
    #[model(primary_key)]
    id: cot::db::Auto<i64>,
    #[model(unique)]
    code: String,
    category: String,
    help_type: String,
    title: String,
    address: String,
    latitude: f64,
    longitude: f64,
    delivered: String,
    state: String,
    created_by: i64,
    created_at: chrono::NaiveDateTime,
    updated_at: chrono::NaiveDateTime,
}
