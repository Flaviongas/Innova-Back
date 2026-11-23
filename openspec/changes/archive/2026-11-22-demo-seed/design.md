# Design

## Context

See `proposal.md` for motivation and `specs/demo-seed/spec.md` for the
behavior contract.

The seed runs inside `App::init`, right after the admin bootstrap, reusing
the live models, validators and the macrosector lookup — no migration
snapshots, no duplicated logic.

## Goals / Non-Goals

**Goals:**

- One command from empty database to explorable system.
- Safe to run repeatedly and safe to forget (flag off = zero effect).
- Demo data that exercises every read path (low stock, delivered lines,
  macrosector present and null).

**Non-Goals:**

- Demo user accounts, randomized factories, reset tooling.
- Backfilling or migrating demo rows (they are identified by fixed codes
  and simply exist or not).

## Decisions

### Seed in `init`, not in a migration

Cot runs all migrations before any `App::init`. A seed migration would run
before the admin user exists, could not attribute rows, and — once recorded
as applied — would never retry on the next boot. Seeding after the admin
bootstrap avoids all three problems and keeps validation logic in one place.

### Fixed, human-readable codes

Demo emergencies use fixed `TMO-DEM0-*` codes (valid Crockford charset) so
docs, tests and humans can reference them deterministically. The marker for
idempotency is the first code.

### Macrosectores derived, not asserted (except null)

Creation and edit paths already derive the sector; the seed calls the same
`locate_id` helper. Tests assert `centro` and `null` outcomes, which pins the
lookup behavior on real data rather than duplicating expectations.

### No `#[no_panic]` on the seed path

Seeding is startup-only administrative code using `save`, `format!` and
allocation throughout; the link-time gate targets request-path helpers.
Covered by integration tests and Clippy instead.

## Risks / Trade-offs

- **Flag left on in shared environments** → Reboots are harmless
  (idempotent no-op), but anyone with the flag sees demo data. Mitigation:
  documented as local-development only.
- **Fixed codes collide with real data** → Practically impossible unless
  someone hand-crafts the same codes; the uniqueness constraint would fail
  loudly rather than corrupt.

## Migration Plan

Deploy; no migration involved. Verify with `INNOVA_SEED_DEMO=1` on a fresh
database, then boot without the flag and confirm nothing changes.

## Open Questions

None.
