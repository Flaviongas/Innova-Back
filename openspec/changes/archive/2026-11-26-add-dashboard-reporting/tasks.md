# Tasks

## 1. Dependencies and cash data model

- [x] 1.1 Add `chrono-tz` to `Cargo.toml` and verify `cargo check` resolves the dependency
- [x] 1.2 Add the `MoneyMovement` model and money-reason constants in `src/models.rs`; verify `cargo check` passes and unit tests cover reason parsing
- [x] 1.3 Add migration `m_0006_money_aid` creating the money movement table and register it in `src/migrations.rs`; verify a fresh test database contains the table and existing migrations still run

## 2. Cash aid recording

- [x] 2.1 Implement the admin-only cash delivery handler with positive integer CLP validation, emergency lookup, `entrega` insertion and `updated_at` refresh; verify handler tests cover success, unknown emergency and invalid amounts
- [x] 2.2 Add `POST /api/admin/emergencies/{id}/money-deliveries` and verify e2e tests cover 201 for an admin, 401 anonymous, 403 non-admin, 404 unknown emergency and 400 invalid amount
- [x] 2.3 Verify cash recording creates no stock movement and leaves emergency state and stock quantities unchanged
- [x] 2.4 Document the cash route and payload in `docs/routes.md`; verify the documented curl succeeds against a running admin session

## 3. Dashboard aggregation

- [x] 3.1 Implement month-window and timezone helpers for `months` 1–12 in `America/Santiago`, including dense month keys and weekday/hour extraction; verify unit tests cover defaults, invalid values, month boundaries and a DST transition
- [x] 3.2 Implement sector resolution with the `costanera` alias and unknown-sector rejection; verify tests cover citywide, canonical id, alias and invalid input
- [x] 3.3 Implement scoped request aggregation for totals, current states, help types, event categories, monthly buckets, heatmap and coverage; verify fixture-based tests assert counts and zero-filled buckets
- [x] 3.4 Implement delivery aggregation for product units, cash deliveries and cash amount, joined by emergency code and grouped by the emergency help type; verify tests cover product-only, cash-only, mixed aid and exclusion of unlinked stock movements
- [x] 3.5 Implement the citywide `by_sector` ranking with all 10 official sectors plus `sin_sector`, including zero-activity sectors, independent of the selected sector; verify tests show a sector filter does not shrink the ranking
- [x] 3.6 Add `GET /api/admin/dashboard` with admin guard, `months`/`sector` parsing and the full response contract; verify e2e tests cover 200 shape, 401, 403, empty period, sector-scoped sections and citywide ranking
- [x] 3.7 Document the dashboard route, response sections and scope rules in `docs/routes.md`; verify the documented request returns the expected fields against a seeded database

## 4. Demo seed

- [x] 4.1 Extend the demo seed structures to carry cash deliveries and per-record date offsets; verify the seed test asserts at least one positive cash delivery on a `dinero` emergency
- [x] 4.2 Spread seeded request and delivery timestamps across at least two calendar months and multiple weekdays while keeping stock non-negative; verify the seed test asserts multiple month buckets and weekdays
- [x] 4.3 Keep the seed idempotent and atomic with the existing marker; verify a second boot leaves item, emergency, stock-movement and cash-movement counts unchanged
- [x] 4.4 Update the demo section in `README.md` with the fresh-database command, cash/dashboard notes and current counts; verify the documented command boots a populated database

## 5. Integration verification

- [x] 5.1 Run `cargo test` and verify all tests pass
- [x] 5.2 Run Clippy with `--all-targets -- -D warnings` and verify no findings
- [x] 5.3 Run the release build and verify zero `no-panic` errors
- [x] 5.4 Boot the seeded release binary, log in as admin, and verify citywide and `sector=centro` dashboard calls return correct totals, cash, monthly buckets, heatmap, citywide ranking, `sin_sector` and the `costanera` alias
- [x] 5.5 Stop the server and remove the local database files; verify no `innova-back` process or `db.sqlite3*` remains

## Workflow follow-up

- Switch the frontend `loadDashboardStats` adapter to the real route and map `costanera-del-cautin` back to `costanera`.
- Make the demo badge and footnote conditional on `stats.demo`, and hide `$0` on product delivery rows when cash-only.
- Remove or map the frontend-only `rural` sector; the backend has no official polygon for it.
- Archive the change after review and verification are complete.
