#![allow(clippy::all)]

//! Derived macrosector on emergency records.

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;

impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "innova-back";
    const MIGRATION_NAME: &'static str = "m_0005_emergency_macrosector";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::add_field()
            .table_name(::cot::db::Identifier::new("innova_back__emergency"))
            .field(::cot::db::migrations::Field::new(
                ::cot::db::Identifier::new("macrosector"),
                <Option<String> as ::cot::db::DatabaseField>::TYPE,
            )
            .null())
            .build(),
    ];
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
    macrosector: Option<String>,
    delivered: String,
    state: String,
    created_by: i64,
    created_at: chrono::NaiveDateTime,
    updated_at: chrono::NaiveDateTime,
}
