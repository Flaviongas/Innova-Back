# Design

## Context

See `proposal.md` for motivation. The relevant current state:

- `Emergency` stores one help type, one current state, a derived `macrosector`, and a JSON `delivered` list. Timestamps are `NaiveDateTime` values written as UTC.
- `StockMovement` is the append-only product ledger; `record_delivery` writes one `entrega` movement per line with the emergency code.
- There is no cash model. `help_type = dinero` is only a label.
- Cot's query builder has no `GROUP BY`, so aggregation is either raw SQL or in-memory.
- The frontend already defines the target shape in `lib/dashboard.ts` (`DashboardStats`) and reads it through `loadDashboardStats`.
- Clippy denies panic-prone patterns (`unwrap_used`, `indexing_slicing`, `arithmetic_side_effects`, `as_conversions`), so aggregation must use checked arithmetic and safe accessors.
- The demo seed currently has 5 stock items, 27 emergencies and 17 product delivery lines, all created at one timestamp, with no cash amounts.

## Goals / Non-Goals

**Goals:**

- One admin-only aggregate endpoint that feeds every section of the existing `DashboardStats` screen.
- A cash-aid ledger that can coexist with product deliveries on the same emergency.
- Correct month, weekday and hour bucketing in `America/Santiago`.
- A citywide territorial ranking that remains citywide while the rest of the dashboard is sector-scoped.
- A demo seed that exercises cash, monthly buckets and the heatmap on a fresh database.

**Non-Goals:**

- Valuing in-kind products in CLP.
- State-transition history, resolution times or funnel metrics.
- Public or unauthenticated dashboard data.
- Replacing the 27-case demo with the frontend mock's 438-case dataset.
- Net-of-adjustment cash reporting or a cash-correction UI.
- Changing the official macrosector catalog or stored sector ids.
- Frontend changes: conditional demo badge, hiding `$0` product rows, and removing or mapping the frontend-only `rural` sector.

## Decisions

### One aggregate endpoint, not two

The frontend has a single `months` selector and one `DashboardStats` object, so a single `GET /api/admin/dashboard` returns every section. "Separate periods" is implemented as two date fields inside the same window: requests by `created_at`, deliveries by their delivery timestamp.

Alternative considered: two endpoints (`/requests`, `/deliveries`). Rejected because the frontend would need two calls and a merge, and the two sections would not share the same window.

### Cash ledger instead of a field on `Emergency`

Use a `MoneyMovement` model:

```text
id
emergency_code
amount_clp        // integer CLP; v1 writes positive entrega rows
reason            // entrega (v1); ajuste/regularizacion reserved
note
created_by
created_at
```

Rationale: multiple partial payments, an audit trail, append-only history and period filtering by payment date. A single `money_amount_clp` field on `Emergency` was rejected because it cannot represent partial payments or corrections without overwriting history.

v1 only writes positive `entrega` rows. The dashboard reports cash delivered, not net of adjustments. The schema keeps `reason` so a later change can add signed `ajuste` rows without a migration.

### Cash-only amount, units include cash deliveries

`amount_clp` is the sum of cash `entrega` rows. Product rows report `amount_clp = 0`. Product valuation is deferred.

`delivered_units` is defined as product quantities plus one unit per cash delivery. This matches the existing frontend mock and keeps the money row visible in the delivery chart. The API must expose product units and cash deliveries separately so the frontend can later change the label without a backend change.

Alternatives considered: product quantities only (money row would have zero bar width), or delivery-line counts (more honest but changes the frontend label). Deferred as a frontend/design decision.

### Dual scope: citywide ranking, scoped everything else

`by_sector` is always computed from the full citywide window, even when `sector` is set. `totals`, `by_need`, `by_delivery_need`, `status`, `monthly`, `heatmap` and `coverage` are scoped to the selected sector.

Rationale: the frontend explicitly renders the territorial ranking as citywide while the rest of the screen is filtered, and highlights the selected sector row.

### Timezone and buckets

Add `chrono-tz` and convert stored UTC timestamps to `America/Santiago` before deriving month, weekday and hour.

- `months` is 1–12; the window starts at the first day of the month N−1 months before the current local month and ends at the current instant.
- Monthly buckets are dense, chronological and keyed `YYYY-MM`.
- The heatmap is 7 × 24, Monday-first, hours 0–23. Every request contributes exactly once.
- The current month is partial; the response reports the resolved period so the frontend can label it.

Alternative considered: fixed offset `−03:00`/`−04:00`. Rejected because Chile's DST transitions would make daily/monthly buckets wrong.

### In-memory aggregation

Load the relevant emergencies, `entrega` stock movements and `entrega` cash movements, then aggregate in Rust with maps. Cot has no `GROUP BY`, and the municipal dataset is small enough that one pass is cheaper than introducing raw SQL.

If volume grows, add indexes on `created_at`, `macrosector` and `help_type`, or move aggregation to raw SQL behind the same response contract.

### Benefit type follows the emergency's help type

Product and cash deliveries are joined back to the emergency by code and grouped by the emergency's `help_type`, not by `StockItem.category`. This matches the confirmed "beneficio = help_type" rule and supports mixed aid: a `dinero` case may also receive products, and an `alimentos` case may receive cash.

Only `entrega` movements with a non-null `emergency_code` count. Manual stock outflows without a case remain warehouse-only.

### Sector alias, no catalog migration

The dashboard accepts `sector=costanera` and resolves it to `costanera-del-cautin`. Responses use the stored canonical id. The frontend adapter maps it back to `costanera` for selection/highlighting.

`rural` has no official polygon and is excluded. Selecting it is a frontend follow-up; the backend treats it as unknown unless the frontend maps it to `sin_sector`.

### Demo seed extension, not mock parity

Keep the 27 curated emergencies and 5 stock items. Add cash rows for the `dinero` cases and spread `created_at` and delivery timestamps across at least two months and multiple weekdays. This makes the dashboard's money, monthly and heatmap sections non-empty without porting the 438-case mock or changing stock sizing.

## API Contract

`GET /api/admin/dashboard?months=12&sector=centro`

Response sections:

```jsonc
{
  "meta": {
    "generated_at": "2026-11-25T14:03:00Z",
    "timezone": "America/Santiago",
    "months": 12,
    "period": { "from": "2025-12-01", "to": "2026-11-25" },
    "sector": null,
    "sector_label": "Ciudad",
    "ranking_scope": "city"
  },
  "totals": {
    "requests": 27,
    "delivered": 7,
    "product_units": 120,
    "money_deliveries": 3,
    "amount_clp": 550000
  },
  "by_need": [{ "help_type": "abrigo", "count": 7 }],
  "by_delivery_need": [
    { "help_type": "abrigo", "product_units": 20, "money_deliveries": 0, "amount_clp": 0 }
  ],
  "by_sector": [
    { "macrosector": "pedro-de-valdivia", "name": "PEDRO DE VALDIVIA",
      "count": 8, "product_units": 44, "money_deliveries": 1, "amount_clp": 250000 },
    { "macrosector": null, "name": "Sin sector",
      "count": 1, "product_units": 0, "money_deliveries": 0, "amount_clp": 0 }
  ],
  "status": [
    { "state": "recibida", "count": 8 },
    { "state": "en_proceso", "count": 12 },
    { "state": "entregada", "count": 7 }
  ],
  "monthly": [{ "month": "2026-11", "requests": 27 }],
  "heatmap": {
    "hours": [0, 1, "…", 23],
    "rows": [{ "weekday": 0, "cells": [{ "hour": 0, "count": 0 }] }]
  },
  "coverage": { "located": 26, "unlocated": 1 }
}
```

Frontend mapping:

| Frontend | Backend |
|---|---|
| `totals.deliveredUnits` | `product_units + money_deliveries` |
| `byDeliveryNeed[].units` | `product_units + money_deliveries` |
| `bySector[].id` | `macrosector`, mapped `costanera-del-cautin` → `costanera` |
| `bySector[].deliveredUnits` | `product_units + money_deliveries` |
| `status[].key/label` | `state` + `stateLabel` |
| `monthly[].key/label` | `month` + short month label |
| `heatmap.rows[].label` | `weekday` + `Lun..Dom` |
| `heatmap.max` | computed from cells |
| `demo` | `false` in the adapter |
| `generatedAt` | format `meta.generated_at` in `America/Santiago` |
| `rangeLabel` | format `meta.period` |
| `sectorLabel` | `meta.sector_label` or “Ciudad” |

`POST /api/admin/emergencies/{id}/money-deliveries` accepts:

```json
{ "amount_clp": 180000, "note": "Transferencia BancoEstado" }
```

It creates a positive `entrega` row, updates the emergency's `updated_at`, and never changes state or stock.

## Risks / Trade-offs

- **State and delivery KPIs disagree** → `delivered` is the current-state count; units and amount are delivery activity. Keep the frontend labels and metadata explicit.
- **Heterogeneous units** → summing mattresses, sacks and sheets is a reported count, not a physical unit. Expose product units and cash deliveries separately so the label can change later.
- **Sector/help-type edits rewrite history** → deliveries join to the emergency's current `macrosector` and `help_type`. If audit accuracy matters, snapshot both on the delivery row in a future change.
- **Demo dashboard is sparser than the mock** → 27 cases across two months, not 438 across twelve. A separate seed-expansion change can close that gap.
- **Cash corrections are deferred** → v1 writes positive `entrega` rows; the schema reserves `reason` for future signed adjustments. Dashboard totals remain gross delivered.
- **Unlinked stock movements are excluded** → the dashboard reports aid tied to a case; manual warehouse outflows stay in the stock ledger.
- **Current month is partial** → the response includes the resolved period so the frontend can label it.
- **Frontend follow-ups** → demo badge, `$0` product rows and `rural` sector must be handled when `loadDashboardStats` is swapped.

## Migration Plan

1. Add migration `m_0006_money_aid` creating `innova_back__money_movement`; no changes to existing tables.
2. Add the model, recording handler, dashboard handler and routes.
3. Add `chrono-tz` and the aggregation helpers.
4. Extend the demo seed with cash rows and backdated timestamps; update seed tests and counts.
5. Update `docs/routes.md` and `README.md`.
6. Deploy backend first; existing databases start with an empty cash table and zero cash KPIs. The frontend adapter can be switched after the route is live.

Rollback: remove the route and drop the cash table. No existing emergency or stock data is modified, so rollback does not lose operational records.

## Open Questions

- When product valuation is wanted, add `unit_value_clp` to stock items and snapshot it on delivery; this change deliberately leaves it out.
- When cash corrections are needed, add signed `ajuste` rows and a correction endpoint; the current ledger schema is ready for it.
- Whether the public lookup should expose cash delivered is deferred; the dashboard is admin-only.
- Whether the demo should grow to the mock's 438-case volume is deferred to a separate seed change.
