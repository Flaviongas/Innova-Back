# Proposal

## Why

The municipal warehouse (bodega) is currently tracked outside any system: the
interview describes existencias with alert thresholds and budget-driven
replenishment, but deliveries against emergencies leave no systematic trace.
This change adds a stock ledger so every unit that leaves the warehouse is
accounted for, while keeping the emergency workflow untouched — recording what
was handed over never moves the emergency's state, which stays a manual admin
decision.

## What Changes

- Add a `StockItem` catalog (admin-managed): concrete product plus
  presentation (`name`, `unit`), `category` from the existing help types
  (never `dinero`), `quantity`, `min_threshold`, active/retired flag. Items
  are retired, not deleted, so history stays trustworthy.
- Add a `StockMovement` ledger: item, signed delta, reason (`compra`,
  `entrega`, `ajuste`, `regularizacion`), optional free-text `note` (e.g. the
  budget reassignment oficio), optional `emergency_code` link, author and
  timestamp.
- Add delivered-object lines to emergencies: recording lines atomically
  decrements stock per line and appends the lines to the emergency record.
  Availability is checked all-or-nothing first — if any line exceeds stock,
  the whole write fails with 400 and nothing moves.
- Outbound writes that would drive a quantity below zero are rejected with
  400. Money never appears: there is no `dinero` stock item by construction.
- Stock lists expose a computed `low_stock` flag (`quantity <=
  min_threshold`) with a `?low_only=true` filter. No push notifications.
- The public emergency lookup gains the delivered lines (`item`, `cantidad`).
- Corrections are append-only: a wrong line is fixed with a new compensating
  line or a manual `ajuste` movement, never by rewriting history.
- Opening quantity on item creation auto-logs as the first inbound movement.

## Capabilities

### New Capabilities

- `stock-tracking`: Item catalog with retirement, movement ledger with
  reasons and notes, threshold-based low-stock flagging, atomic
  availability-checked outbound writes.

### Modified Capabilities

- `emergency-tracking`: the record gains append-only delivered-object lines
  written through the new endpoint; the public lookup view gains those lines.
  State lifecycle behavior is unchanged — recording delivered objects never
  moves state.

## Impact

- **API surface**: `POST /api/admin/stock/items`, `GET
  /api/admin/stock/items` (+ `?low_only`), `PATCH
  /api/admin/stock/items/{id}` (edit/retire), `POST
  /api/admin/stock/movements`, `POST
  /api/admin/emergencies/{id}/deliveries`. No public-route changes beyond the
  added lookup fields.
- **Code**: new `src/stock.rs` (or equivalent module) following the existing
  `emergencies.rs` patterns; `Emergency` model gains the delivered-lines
  association; two migrations; `docs/routes.md` and `README.md` updates.
- **Data**: new `innova_back__stock_item` and `innova_back__stock_movement`
  tables; new delivered-lines association for emergencies. No backfill: no
  production rows exist yet.
- **Out of scope**: macrosector inference, map rendering, geocoding, push
  notifications, per-macrosector stock, budget management beyond the free-text
  note, enforced state transitions.
