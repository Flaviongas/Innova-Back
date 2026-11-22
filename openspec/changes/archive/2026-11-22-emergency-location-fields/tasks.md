# Tasks

## 1. Model and migration

- [x] 1.1 Add `address: String`, `latitude: f64`, `longitude: f64` to the `Emergency` model and the migration snapshot; verify the model compiles against the new columns
- [x] 1.2 Add the migration adding non-nullable `address`, `latitude`, `longitude` columns to `innova_back__emergency`, and verify a fresh `cargo run` creates them in `db.sqlite3`

## 2. Validation and views

- [x] 2.1 Implement address validation (3–200 chars) and coordinate validation (finite, latitude −90..90, longitude −180..180, explicit NaN/infinity rejection) with unit tests, annotating the pure helpers with `#[no_panic]`; verify `cargo build --release` links without a `no-panic` error
- [x] 2.2 Expose `address`, `latitude`, `longitude` in both admin and public views; verify the public key-set test lists exactly the allowlisted fields
- [x] 2.3 Run Clippy against the touched modules and resolve findings without weakening the panic-family denies

## 3. Endpoints and integration verification

- [x] 3.1 Require `address`, `latitude`, `longitude` on `POST /api/admin/emergencies` and accept them on `PATCH /api/admin/emergencies/{id}`; verify 201/200 on valid input and 400 on missing, out-of-range or non-finite coordinates
- [x] 3.2 Extend the end-to-end test to cover location creation, edits, validation rejections and the public lookup view; verify a regular user still receives 403 on admin routes
- [x] 3.3 Update `docs/routes.md` and `README.md` with the new fields and examples, and verify the documented curl commands work against the running service
- [x] 3.4 Run `cargo test` and `cargo clippy --all-targets -- -D warnings`, verifying both complete successfully
- [x] 3.5 Run `cargo build --release` and verify the linker reports no `ERROR[no-panic]` findings, then run the manual flow on a fresh database including an out-of-range coordinate rejection

## Workflow follow-up

- Review the generated artifacts with the team before implementation.
- Archive the change after the review requirements are satisfied.
- Verify the archived specs under `openspec/specs/`.
