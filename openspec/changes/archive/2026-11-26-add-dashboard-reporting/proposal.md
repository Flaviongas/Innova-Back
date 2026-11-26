# Proposal

## Why

The admin frontend already ships an `Indicadores` dashboard against a deterministic mock (`lib/dashboard.ts` / `lib/dashboard-mock.ts`), but the backend has no aggregate reporting route and no way to record cash aid. The screen cannot be connected to real data, and the “monto entregado” KPI has no backend source at all.

## What Changes

- Add an admin-only aggregate endpoint `GET /api/admin/dashboard` that returns the data needed by the existing `DashboardStats` contract: request totals, deliveries by need, citywide territorial ranking, current-state distribution, monthly request buckets, weekday × hour heatmap and coverage counters.
- Apply one `months` window (1–12 calendar months) to both domains: requests are filtered by `created_at`, deliveries by their delivery timestamp. Use `America/Santiago` for month, weekday and hour buckets.
- Keep the territorial ranking citywide even when a sector is selected; scope every other section to the selected sector.
- Add a cash-aid ledger so administrators can record money delivered against an emergency. Cash aid may be recorded on any help type because a single record may receive both goods and money; recording cash never changes the emergency state.
- Report `amount_clp` as cash delivered only. Valuation of in-kind goods is explicitly deferred.
- Accept `costanera` as an input alias for the stored `costanera-del-cautin` sector id so the frontend selector can call the endpoint without a catalog migration.
- Extend the demo seed with cash deliveries and dates spread across the reporting window so the dashboard’s money, monthly and heatmap sections are exercised on a fresh demo database.

## Capabilities

### New Capabilities

- `reporting`: admin-only aggregate dashboard data, including period and territory semantics, citywide ranking, monthly and heatmap buckets, and cash-delivered totals.
- `money-aid`: append-only cash-aid ledger and admin recording endpoint, linked to emergency records and independent of stock and state.

### Modified Capabilities

- `demo-seed`: the demo dataset now includes cash deliveries and timestamps spread across the reporting window, while remaining env-gated, idempotent and atomic.

## Impact

- New database model and migration for cash movements.
- New route module for dashboard aggregation and a new route for recording cash aid.
- New dependency: `chrono-tz` for DST-correct `America/Santiago` bucketing.
- Demo seed, seed tests, route documentation and README updates.
- No change to stock ledger semantics, emergency state transitions or public lookup authorization.
- Frontend follow-ups outside this change: conditional demo badge, hiding `$0` on product rows when cash-only, and removing or mapping the frontend-only `rural` sector.
