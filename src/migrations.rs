//!
//! List of migrations for the current app.
//!

pub mod m_0001_initial;
pub mod m_0002_emergency;
pub mod m_0003_emergency_location;
pub mod m_0004_stock;
pub mod m_0005_emergency_macrosector;
pub mod m_0006_money_aid;

/// The list of migrations for current app.
pub const MIGRATIONS: &[&::cot::db::migrations::SyncDynMigration] = &[
    &m_0001_initial::Migration,
    &m_0002_emergency::Migration,
    &m_0003_emergency_location::Migration,
    &m_0004_stock::Migration,
    &m_0005_emergency_macrosector::Migration,
    &m_0006_money_aid::Migration,
];
