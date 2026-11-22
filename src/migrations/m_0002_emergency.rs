#![allow(clippy::all)]

//! Event-level emergency records with short public lookup codes.

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;

impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "innova-back";
    const MIGRATION_NAME: &'static str = "m_0002_emergency";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::create_model()
            .table_name(::cot::db::Identifier::new("innova_back__emergency"))
            .fields(&[
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("id"),
                    <cot::db::Auto<i64> as ::cot::db::DatabaseField>::TYPE,
                )
                .auto()
                .primary_key(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("code"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                )
                .unique(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("category"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("help_type"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("title"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("state"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("created_by"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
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
    state: String,
    created_by: i64,
    created_at: chrono::NaiveDateTime,
    updated_at: chrono::NaiveDateTime,
}
