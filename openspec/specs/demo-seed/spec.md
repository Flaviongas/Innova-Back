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
- **THEN** no demo items, movements or emergencies exist afterwards

#### Scenario: Flag set on a fresh database

- **WHEN** the service boots with `INNOVA_SEED_DEMO=1`
- **THEN** 3 stock items with opening `compra` movements and 3 emergencies with `entrega` movements exist afterwards

### Requirement: Seed idempotency and atomicity

The seed MUST be a no-op when the marker emergency already exists, and all
writes MUST happen in a single transaction so a failure leaves no partial
rows.

#### Scenario: Reboot with the flag still set

- **WHEN** the service boots again with the flag set
- **THEN** item, movement and emergency counts are unchanged

### Requirement: Demo content shape

The seeded data MUST cover the system's key paths: an item below its
threshold (visible via `low_only`), an emergency per macrosector case
(inside `centro`, inside `amanecer`, outside all polygons), delivered lines
with matching `entrega` movements, and an `entregada` record. Macrosectores
MUST be derived through the normal lookup path, not hardcoded — except the
off-map record, which MUST store null.

#### Scenario: Content check

- **WHEN** the seed runs on a fresh database
- **THEN** the CENTRO emergency shows `macrosector: centro`, the off-map one shows `macrosector: null`, and quantities reflect opening stock minus recorded deliveries
