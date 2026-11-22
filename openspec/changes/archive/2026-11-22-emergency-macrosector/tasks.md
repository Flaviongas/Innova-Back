# Tasks

## 1. Model and migration

- [x] 1.1 Add nullable `macrosector: Option<String>` to the `Emergency` model and the migration snapshot; verify the model compiles against the new column
- [x] 1.2 Add the migration adding nullable `macrosector` to `innova_back__emergency`, and verify a fresh `cargo run` creates it in `db.sqlite3`

## 2. Derivation and views

- [x] 2.1 Derive and store the sector id on emergency creation (null outside all polygons), with unit tests covering inside, outside and boundary-adjacent points through the shared lookup path
- [x] 2.2 Re-derive only when an edit request changes coordinates; leave the stored value untouched otherwise, with unit tests for both paths
- [x] 2.3 Expose `macrosector` (id or null) in admin and public emergency views; extend the public key-set test
- [x] 2.4 Run `cargo clippy --all-targets -- -D warnings`, verifying it passes with no new allows

## 3. Verification and docs

- [x] 3.1 Extend the end-to-end test: create inside CENTRO asserts stored `centro`, create outside asserts null, coordinate edit re-derives, title-only edit preserves
- [x] 3.2 Update `docs/routes.md` and `README.md` with the derived field, its semantics and an example; verify the documented curl commands work against the running service

- [x] 3.3 Run `cargo test` and `cargo clippy --all-targets -- -D warnings`, verifying both complete successfully
- [x] 3.4 Run `cargo build --release` with zero `no-panic` errors, then run the manual flow on a fresh database: create two emergencies (inside and outside sectors), move one via coordinate edit, and confirm the lookup shows both values

## Workflow follow-up

- Review the generated artifacts with the team before implementation.
- Archive the change after the review requirements are satisfied.
- Verify the archived specs under `openspec/specs/`.
