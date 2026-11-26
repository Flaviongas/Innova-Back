# Demo Seed Specification

## Purpose

Gives reviewers and new developers a one-command populated system that
exercises accounts, stock, deliveries, macrosector assignment and the public
lookup together.

## Requirements

### Requirement: Env-gated demo seed

The system SHALL seed a fixed demo dataset on boot if and only if the
`INNOVA_SEED_DEMO` environment variable is `1` or `true`. Without the
variable (or with any other value), boot MUST create no demo rows.

#### Scenario: Flag absent

- **WHEN** the service boots without `INNOVA_SEED_DEMO` set
- **THEN** no demo items, movements, cash deliveries or emergencies exist afterwards

#### Scenario: Flag set on a fresh database

- **WHEN** the service boots with `INNOVA_SEED_DEMO=1`
- **THEN** 5 stock items with opening `compra` movements, 27 emergencies with `entrega` movements, and cash deliveries on `dinero` emergencies exist afterwards

### Requirement: Seed idempotency and atomicity

The seed MUST be a no-op when the marker emergency already exists, and all
writes MUST happen in a single transaction so a failure leaves no partial
rows.

#### Scenario: Reboot with the flag still set

- **WHEN** the service boots again with the flag set
- **THEN** item, movement and emergency counts are unchanged

### Requirement: Demo content shape

The seeded data MUST cover: a low-stock item, all 10 official macrosectors
plus an off-map record, product deliveries with matching `entrega` movements,
cash deliveries on `dinero` records, and an `entregada` record. Macrosectores
MUST be derived through lookup, not hardcoded, except the off-map record
(null). Timestamps MUST span at least two calendar months and multiple
weekdays so dashboard buckets are non-empty.

#### Scenario: Content check

- **WHEN** the seed runs on a fresh database
- **THEN** the CENTRO emergency shows `macrosector: centro`, the off-map one shows `macrosector: null`, and quantities reflect opening stock minus recorded deliveries

#### Scenario: Cash content

- **WHEN** the seed runs on a fresh database
- **THEN** at least one `dinero` emergency has a positive cash delivery

#### Scenario: Reporting window content

- **WHEN** the seed runs on a fresh database
- **THEN** requests exist in at least two monthly buckets and more than one weekday

#### Scenario: Sector coverage

- **WHEN** the seed runs on a fresh database
- **THEN** every official macrosector id appears among the demo emergencies
