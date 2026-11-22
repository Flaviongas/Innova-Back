# Tasks

## 1. Data model and migration

- [x] 1.1 Implement the `Emergency` model with `code` (unique), `category`, `help_type`, `title`, `state`, `created_by` and timestamps, plus parsing wrappers for category, help type and state following the existing `Role` pattern; verify a create/read round trip
- [x] 1.2 Add the migration creating `innova_back__emergency` with the unique code index, and verify a fresh `cargo run` creates the table in `db.sqlite3`

## 2. Code generation and validation helpers

- [x] 2.1 Implement short-code generation (`TMO-XXXX-XXXX`, Crockford Base32, retry on collision) with unit tests covering format, uniqueness across many generations and character-set restrictions
- [x] 2.2 Implement code normalization (uppercase, strip spaces and hyphens, rebuild canonical shape) and title validation (3–120 chars, reject RUT-like and phone-like patterns) with unit tests, and annotate the pure parsing/validation helpers with `#[no_panic]` (normalization excluded: it allocates a `String`, like `hash_token`); verify `cargo build --release` links without a `no-panic` error
- [x] 2.3 Run Clippy against the new helpers and resolve findings without weakening the panic-family denies

## 3. Admin endpoints

- [x] 3.1 Implement `POST /api/admin/emergencies` with category, help type, title and optional initial-state validation, code generation and `created_by` recording; verify 201 with default `recibida`, 201 with explicit `entregada`, 400 for invalid values, 401 anonymous and 403 non-admin
- [x] 3.2 Implement `GET /api/admin/emergencies` listing all records for administrators; verify 200 for admins, 401 anonymous and 403 non-admin
- [x] 3.3 Implement `PATCH /api/admin/emergencies/{id}` for field edits and `PATCH /api/admin/emergencies/{id}/state` for state moves, both editable by any admin with no ownership check; verify 200 updates, 400 invalid values, 404 unknown records, 401 anonymous and 403 non-admin
- [x] 3.4 Add tests proving admin A can edit a record created by admin B, and run Clippy against the admin handlers

## 4. Public lookup endpoint

- [x] 4.1 Implement `GET /api/emergencies/lookup?code=...` returning code, category, help type, title, state and timestamps with no authentication; verify 200 for exact, lowercase and spaced/hyphenated code variants
- [x] 4.2 Verify unknown and malformed codes return 404 JSON, wrong methods return 405, and the service answers health checks afterwards; add tests proving the public response contains no fields beyond the allowlisted view
- [x] 4.3 Run Clippy against the public handler and confirm no new warnings

## 5. Documentation and integration verification

- [x] 5.1 Update `docs/routes.md` with the five new routes, request/response shapes, status codes and the one-record-per-event plus one-help-type-per-record conventions; verify every documented example against the running service
- [x] 5.2 Update `README.md` if the quick-start or endpoint table needs the new routes, and verify the documented curl commands work
- [x] 5.3 Run `cargo test` and `cargo clippy --all-targets -- -D warnings`, verifying both complete successfully
- [x] 5.4 Run `cargo build --release` and verify the linker reports no `ERROR[no-panic]` findings
- [x] 5.5 Start the service against a fresh database and run the full manual flow: seed admin, create two records for one event with different help types, advance states, look both codes up anonymously, and confirm a regular user receives 403 on admin routes

## Workflow follow-up

- Review the generated artifacts with the team before implementation.
- Archive the change after the review requirements are satisfied.
- Verify the archived specs under `openspec/specs/`.
