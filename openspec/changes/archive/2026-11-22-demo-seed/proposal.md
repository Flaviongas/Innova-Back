# Proposal

## Why

Reviewers and new developers need a one-command way to see the whole system
working: accounts, stock, emergencies with delivered lines, and auto-assigned
macrosectors. Hand-building that state through a dozen API calls is slow and
error-prone, so the backend ships an optional, clearly-marked demo dataset.

## What Changes

- On boot, when `INNOVA_SEED_DEMO` is set to `1` or `true`, the app seeds a
  fixed demo dataset after the admin bootstrap: 3 stock items with opening
  `compra` movements, 3 emergencies (centro/entregada with a delivery,
  amanecer/en_proceso with two deliveries, one off-map with no macrosector),
  and matching `entrega` movements. Macrosectores are derived through the
  normal lookup path, not hardcoded.
- The seed is idempotent (skips when the marker emergency `TMO-DEM0-AB12`
  exists) and atomic (single transaction, so a failure leaves no partial
  rows). Without the env var, boot behavior is unchanged.
- A migration was deliberately NOT used: Cot runs migrations before
  `App::init` creates the admin, so a migration could not attribute rows on
  a fresh database and would never retry. Seeding in `init` reuses the
  existing admin and the live validation logic.
- Documented in `README.md` ("Datos de demostración") with the exact
  commands and public lookup codes.

## Capabilities

### New Capabilities

- `demo-seed`: Env-gated, idempotent boot-time demo dataset covering stock,
  emergencies with delivered lines and auto-assigned macrosectores.

### Modified Capabilities

None. No existing capability's requirements change.

## Impact

- **API surface**: none. Same endpoints, same shapes.
- **Code**: `src/seed.rs` (plus `App::init` hook), `README.md` docs.
- **Data**: rows only when the env var is set; production boots are
  unaffected.
- **Out of scope**: demo user accounts, reset/wipe tooling, factory-style
  randomized fixtures.
