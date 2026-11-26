# Spec Delta

## MODIFIED Requirements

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
