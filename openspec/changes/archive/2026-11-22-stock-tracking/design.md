# Design

## Context

See `proposal.md` for motivation and `specs/stock-tracking/spec.md` plus
`specs/emergency-tracking/spec.md` for the behavior contract.

Innova-Back is a Rust service on Cot 0.8 with SQLite, bearer-token auth and
role guards (`require_admin`), JSON errors, a deny-level Clippy policy and a
`no-panic` gate on pure helpers. This change adds the first inventory domain
next to the existing account and emergency domains.

## Goals / Non-Goals

**Goals:**

- Reuse the existing admin guard, JSON error shape, test style and lint gates.
- Make stock moves atomic and auditable: no partial writes, no silent edits.
- Keep the emergency state machine untouched by stock writes.
- Keep the schema portable through Cot's ORM.

**Non-Goals:**

- Macrosector inference, map rendering, geocoding.
- Push notifications or email alerts for low stock.
- Per-macrosector stock, budget management beyond the note field.
- Editing or deleting history (movements or delivered lines).

## Decisions

### `StockItem` + `StockMovement`, quantity derived from the log

`StockItem` stores `name` (unique), `unit`, `category`, `min_threshold`,
`active` and a cached `quantity`. `StockMovement` stores `item_id`,
signed `delta`, `reason`, optional `note`, optional `emergency_code`,
`created_by`, `created_at`. Quantity on the item is the cached running total,
updated in the same transaction as the movement insert, so readers never sum
the log on the hot path while the log remains the source of truth for audits.

*Alternative considered:* deriving quantity live with `SUM(delta)`. Correct
but slower per read and harder to order/filter; the cached total with
transactional updates is the standard compromise.

### Retire, don't delete; append, don't edit

Items are retired via an `active` flag; retired items reject new writes but
keep their history. Movements and delivered lines are insert-only. Corrections
use compensating writes. This preserves the rendición property the whole
municipal process depends on.

### Delivered lines live on the emergency write path, not in a Delivery table

`POST /api/admin/emergencies/{id}/deliveries` accepts `{ lines: [{ item_id,
quantity }] }`, validates everything (known active items, positive
quantities), checks availability for all lines, then in one transaction
inserts movements, decrements quantities and appends the lines to the
emergency. The emergency's own state field is never written by this handler —
the decoupling the user required is enforced by simply not touching it.

*Alternative considered:* a first-class `Delivery` model. Rejected: it adds a
join and an id nobody needs; lines embedded on the emergency plus movements
in the ledger cover both the "what did this family get?" and the "where did
stock go?" questions.

### Money excluded by catalog, not by code path

There is no `dinero` category value, so no stock item can represent money and
no delivered line can reference it. The exclusion is structural.

### `#[no_panic]` on the new pure helpers

Quantity arithmetic uses checked operations with explicit 400s on underflow
(double protection alongside the pre-check), keeping the deny-level
`arithmetic_side_effects` lint satisfied. Validation helpers follow the
existing `cfg_attr(not(debug_assertions), …)` pattern.

## Risks / Trade-offs

- **Two writers, one quantity** → Concurrent deliveries could race the
  availability check. Mitigation: SQLite serializes writers; the check and
  the write share one transaction. A future Postgres deployment keeps the
  same transaction boundary.
- **Cached quantity drift** → A bug could desync the cached total from the
  log sum. Mitigation: single write path for all stock changes; a
  reconciliation check can sum the log if ever needed.
- **Exact addresses identifying households** → Accepted by explicit user
  decision (see change `emergency-location-fields`); delivered lines add no
  new PII beyond item names and quantities.

## Migration Plan

1. Deploy; Cot applies migrations creating `innova_back__stock_item`,
   `innova_back__stock_movement` and the delivered-lines association.
2. Verify: create item → record delivery → stock drops and movement exists;
   over-draw → 400 with nothing moved; state unchanged after delivery;
   public lookup shows the lines.
3. Rollback: stop, deploy previous binary, drop the new tables/columns. No
  other data depends on them.

## Open Questions

None.
