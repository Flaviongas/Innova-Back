#![allow(clippy::all)]

//! Initial schema: application profile data linked to authentication users.

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;

impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "innova-back";
    const MIGRATION_NAME: &'static str = "m_0001_initial";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::create_model()
            .table_name(::cot::db::Identifier::new("innova_back__user_profile"))
            .fields(&[
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("id"),
                    <cot::db::Auto<i64> as ::cot::db::DatabaseField>::TYPE,
                )
                .auto()
                .primary_key(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("user_id"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
                )
                .unique(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("role"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("display_name"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("active"),
                    <bool as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("created_at"),
                    <chrono::NaiveDateTime as ::cot::db::DatabaseField>::TYPE,
                ),
            ])
            .build(),
        ::cot::db::migrations::Operation::create_model()
            .table_name(::cot::db::Identifier::new("innova_back__api_token"))
            .fields(&[
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("id"),
                    <cot::db::Auto<i64> as ::cot::db::DatabaseField>::TYPE,
                )
                .auto()
                .primary_key(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("user_id"),
                    <i64 as ::cot::db::DatabaseField>::TYPE,
                ),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("token_hash"),
                    <String as ::cot::db::DatabaseField>::TYPE,
                )
                .unique(),
                ::cot::db::migrations::Field::new(
                    ::cot::db::Identifier::new("created_at"),
                    <chrono::NaiveDateTime as ::cot::db::DatabaseField>::TYPE,
                ),
            ])
            .build(),
    ];
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _UserProfile {
    #[model(primary_key)]
    id: cot::db::Auto<i64>,
    #[model(unique)]
    user_id: i64,
    role: String,
    display_name: String,
    active: bool,
    created_at: chrono::NaiveDateTime,
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _ApiToken {
    #[model(primary_key)]
    id: cot::db::Auto<i64>,
    user_id: i64,
    #[model(unique)]
    token_hash: String,
    created_at: chrono::NaiveDateTime,
}
