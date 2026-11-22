# Tasks

## 1. Dependencies, lint policy and project setup

- [x] 1.1 Add Cot 0.8 with only the `sqlite` and `json` features, plus `serde`, `chrono`, `rand`, `blake3`, `hex` and `no-panic`; pin `email_address` to 0.2.9 for Cot compatibility, and verify `cargo check` succeeds
- [x] 1.2 Configure the SQLite database URL in `config/dev.toml` and `config/prod.toml.example`, and verify the service starts and answers `GET /api/health`
- [x] 1.3 Enable Cot's JSON feature and configure Serde derives for request and response DTOs, verifying serialization compiles
- [x] 1.4 Add the `[lints.clippy]` configuration with `pedantic`/`nursery` denied at priority `-1` and the panic-family restrictions denied, normalizing `indexing slicing` to `indexing_slicing` and separating `unchecked_time_subtraction`; verify `cargo clippy --all-targets -- -D warnings` runs
- [x] 1.5 Triage the initial Clippy findings, applying only narrow documented allows where Cot-generated code or transitive dependency versions are outside our control, and verify the lint command exits successfully
- [x] 1.6 Add the build-profile settings needed by `no-panic` (`opt-level = 1` for dev and fat LTO with one codegen unit for release) and document the quality gates in `README.md`; verify the documented commands run

## 2. Data model and migrations

- [x] 2.1 Implement the `Role` wrapper with `admin`/`user` conversion and the `UserProfile` model linked by unique `user_id`; verify a create/read round trip
- [x] 2.2 Implement the `ApiToken` model with a unique token hash and creation timestamp; verify duplicate hashes are rejected by the database
- [x] 2.3 Add the migration that creates `innova_back__user_profile` and `innova_back__api_token`, and verify a fresh `cargo run` creates both tables in `db.sqlite3`
- [x] 2.4 Annotate the synchronous `Role` and `UserProfile` helpers with `#[no_panic]` and verify `cargo build --release` links, then run Clippy against the model module

## 3. Token authentication and guards

- [x] 3.1 Implement token generation (32 random bytes, hex encoded) and BLAKE3 hashing, with unit tests covering hash stability and token length
- [x] 3.2 Implement the `ApiSession` extractor that parses `Authorization: Bearer`, resolves the token hash, user and profile, and returns an anonymous session for missing, unknown or deactivated accounts; verify with tests for valid, missing and malformed headers
- [x] 3.3 Implement `require_user` and `require_admin` plus the `ApiError` JSON response type, and verify anonymous requests return 401 while non-admin requests return 403
- [x] 3.4 Add the project-level JSON error handler for invalid JSON, unsupported media types, unknown routes and internal errors, and verify each response has a JSON `error` field with the correct status
- [x] 3.5 Annotate the bearer-value parsing and role-parsing helpers with `#[no_panic]`; keep `hash_token` under lint and unit-test coverage because BLAKE3 and string allocation retain panic paths, and verify `cargo build --release` links without a `no-panic` error
- [x] 3.6 Run Clippy against the authentication module and resolve findings without weakening the panic-family denies

## 4. Public authentication endpoints

- [x] 4.1 Implement `POST /api/auth/register` with username, display-name and password validation, duplicate detection, transactional user/profile creation and token issuance; verify 201, 400 and 409 responses
- [x] 4.2 Implement `POST /api/auth/login` to verify credentials, reject deactivated accounts and issue a token; verify 200, 401 and 403 responses
- [x] 4.3 Implement `POST /api/auth/logout` to revoke only the current token and `GET /api/me` to return the authenticated account; verify 204 then 401 after logout
- [x] 4.4 Annotate the synchronous registration validation helpers with `#[no_panic]`; verify the release link succeeds and run Clippy against the auth handlers
- [x] 4.5 Document the authentication flow, endpoint examples and the async-handler limitation of `no-panic` in `README.md`, and verify the documented curl commands work

## 5. Administrator endpoints

- [x] 5.1 Implement `GET /api/admin/users` and `GET /api/admin/stats`; verify an administrator receives account data and counters, a regular user receives 403, and an anonymous client receives 401
- [x] 5.2 Implement `PATCH /api/admin/users/{id}/role` with `admin`/`user` validation and self-change protection; verify promotion, demotion, 400 for invalid/self changes and 404 for unknown accounts
- [x] 5.3 Implement `PATCH /api/admin/users/{id}/status` with self-deactivation protection and transactional revocation of all tokens on deactivation; verify the old token returns 401, login returns 403 while inactive, and login succeeds after reactivation with a new token
- [x] 5.4 Run Clippy against the admin module and add tests covering 401, 403, 400, 404 and the self-protection responses
- [x] 5.5 Document the administrator endpoints and self-protection rules in `README.md`, and verify the documented examples work against a promoted test account

## 6. Bootstrap and integration verification

- [x] 6.1 Implement the first-boot administrator seed in `App::init` using `ADMIN_USERNAME`, `ADMIN_PASSWORD` and `ADMIN_DISPLAY_NAME`, with defaults for development; verify an empty database creates one admin and that restarting does not duplicate it or change its role
- [x] 6.2 Add an end-to-end integration test covering register, `GET /api/me`, regular-user 403 on admin routes, admin login, promotion, demotion, deactivation, token revocation and reactivation
- [x] 6.3 Run `cargo test` and `cargo clippy --all-targets -- -D warnings`, verifying both complete successfully
- [x] 6.4 Run `cargo build --release` and verify the linker reports no `ERROR[no-panic]` findings
- [x] 6.5 Start the service against a fresh database, run the README quick-start commands, and verify the service survives malformed JSON, malformed bearer headers and invalid path identifiers

## Workflow follow-up

- Review the generated artifacts with the team before implementation.
- Archive the change after the review requirements are satisfied.
- Verify the archived specs under `openspec/specs/`.
