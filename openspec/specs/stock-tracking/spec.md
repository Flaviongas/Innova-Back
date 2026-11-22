# Stock Tracking Specification

## Purpose

Gives the municipal warehouse a systematic ledger: what exists, what left, why
and for which emergency, with threshold alerts that imitate the real bodega's
replenishment warnings.

## Requirements

### Requirement: Stock item catalog

The system SHALL allow administrators to create stock items with a name, a
unit of presentation, a category from the closed set `alimentos`, `higiene`,
`abrigo`, `materiales`, `otro` (never `dinero`), a non-negative quantity and a
non-negative alert threshold. Item names MUST be unique. Items are retired, not
deleted: a retired item disappears from selection but its history remains.

#### Scenario: Successful creation

- **WHEN** an administrator submits a valid name, unit, category, quantity and threshold
- **THEN** the system creates the item and responds with HTTP 201
- **THEN** an initial inbound movement is auto-logged when the opening quantity is greater than zero

#### Scenario: Duplicate name

- **WHEN** an administrator submits a name that already exists
- **THEN** the system responds with HTTP 409 and creates no item

#### Scenario: Invalid category or negative values

- **WHEN** an administrator submits a category outside the closed set, a negative quantity or a negative threshold
- **THEN** the system responds with HTTP 400 and creates no item

#### Scenario: Retirement preserves history

- **WHEN** an administrator retires an item that already has movements
- **THEN** the item is excluded from new writes but its past movements remain listed

#### Scenario: Regular user attempts management

- **WHEN** a non-admin account submits a stock write request
- **THEN** the system responds with HTTP 403

### Requirement: Movement ledger

The system SHALL record every stock change as a movement with the item, a
non-zero signed delta, a reason from the closed set `compra`, `entrega`,
`ajuste`, `regularizacion`, an optional free-text note and an optional
emergency code. Outbound movements MUST NOT drive an item's quantity below
zero.

#### Scenario: Inbound purchase with budget note

- **WHEN** an administrator records a positive delta with reason `compra` and a note referencing the budget reassignment
- **THEN** the system responds with HTTP 201 and the item quantity grows by the delta

#### Scenario: Over-draw rejected

- **WHEN** an administrator records an outbound movement larger than the current quantity
- **THEN** the system responds with HTTP 400 and no movement is recorded

#### Scenario: Corrections are append-only

- **WHEN** an administrator needs to fix a wrong past movement
- **THEN** they record a compensating `ajuste` movement; past movements are never edited or deleted

### Requirement: Low-stock flagging

Every stock list entry MUST carry a computed `low_stock` flag that is true
exactly when `quantity <= min_threshold`. The list MUST support a `low_only`
filter returning only flagged items.

#### Scenario: Threshold reached

- **WHEN** an item's quantity drops to or below its threshold
- **THEN** subsequent list responses mark it `low_stock: true`

#### Scenario: Filtered list

- **WHEN** an administrator requests the stock list with `low_only=true`
- **THEN** the system responds with HTTP 200 and only flagged items
