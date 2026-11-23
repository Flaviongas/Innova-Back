# Tasks

## 1. Seed implementation

- [x] 1.1 Implement `src/seed.rs` with fixed demo items, emergencies and movements, gated on `INNOVA_SEED_DEMO=1|true`, hooked after the admin bootstrap in `App::init`
- [x] 1.2 Make seeding idempotent (marker emergency) and atomic (single transaction); verify with a test that runs the seed twice and asserts exact counts

## 2. Verification and docs

- [x] 2.1 Add the idempotency/content test and the `macrosector` assertions (`centro` derived, off-map null); verify `cargo test` passes
- [x] 2.2 Document the demo dataset and lookup codes in `README.md`; verify the documented commands against a fresh seeded database
- [x] 2.3 Run `cargo test` (34 passed) and `cargo clippy --all-targets -- -D warnings`, verifying both complete successfully
- [x] 2.4 Run `cargo build --release` with zero `no-panic` errors; run the manual seeded flow and confirm public lookups, low-stock flag and idempotent reboot

## Workflow follow-up

- Review the generated artifacts with the team before implementation.
- Archive the change after the review requirements are satisfied.
- Verify the archived specs under `openspec/specs/`.
