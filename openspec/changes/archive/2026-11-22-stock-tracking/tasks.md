# Tasks

## 1. Model and migration

- [x] 1.1 Implement `StockItem` (name unique, unit, category, quantity, threshold, active) and `StockMovement` (item, delta, reason, note, emergency code, author, timestamp) models plus the delivered-lines association on emergencies; verify the models compile against the new columns
- [x] 1.2 Add migrations creating `innova_back__stock_item` and `innova_back__stock_movement` plus the delivered-lines storage, and verify a fresh `cargo run` creates them in `db.sqlite3`

## 2. Catalog, ledger and flags

- [x] 2.1 Implement item CRUD with retirement (never delete), unique-name 409s, category validation and opening-quantity auto-logging, with unit tests; verify 201/200 and 400/404/409 paths
- [x] 2.2 Implement movement recording with reason validation, all-or-nothing availability checks and below-zero rejection, with unit tests covering over-draw and compensating adjustments
- [x] 2.3 Expose `low_stock` on list entries with the `low_only` filter, and annotate new pure helpers with `#[no_panic]`; verify `cargo clippy --all-targets -- -D warnings` passes and `cargo build --release` links cleanly

## 3. Deliveries and verification

- [x] 3.1 Implement `POST /api/admin/emergencies/{id}/deliveries` with atomic multi-line writes, per-line `entrega` movements and state untouched; verify 200 on success, 400 on short stock/unknown or retired items/non-positive quantities with nothing moved, 401 anonymous and 403 non-admin
- [x] 3.2 Show delivered lines in admin and public emergency views; extend the public key-set test and prove a regular user still receives 403 on admin routes
- [x] 3.3 Update `docs/routes.md` and `README.md` with the new routes, shapes and conventions; verify the documented examples work against the running service
- [x] 3.4 Run `cargo test` and `cargo clippy --all-targets -- -D warnings`, verifying both complete successfully
- [x] 3.5 Run `cargo build --release` with zero `no-panic` errors, then run the manual flow on a fresh database: seed item, record a delivery, trigger low stock, attempt an over-draw, and look the emergency up anonymously

## Workflow follow-up

- Review the generated artifacts with the team before implementation.
- Archive the change after the review requirements are satisfied.
- Verify the archived specs under `openspec/specs/`.
