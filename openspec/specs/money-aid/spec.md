# Money Aid Specification

## Purpose

Records and audits cash aid delivered against emergency records without affecting stock quantities or emergency state, so the municipality can report monetary help alongside in-kind aid.

## Requirements

### Requirement: Admin-only cash recording

The system SHALL allow only administrators to record cash aid against an existing emergency. Anonymous requests MUST receive HTTP 401 and non-admin accounts MUST receive HTTP 403; neither may create a cash delivery.

#### Scenario: Administrator records cash

- **WHEN** an administrator submits a valid cash delivery for an existing emergency
- **THEN** the system stores the cash delivery and responds with HTTP 201

#### Scenario: Regular user is refused

- **WHEN** a non-admin account submits a cash delivery
- **THEN** the system responds with HTTP 403 and stores nothing

#### Scenario: Anonymous request is refused

- **WHEN** a client without a valid bearer token submits a cash delivery
- **THEN** the system responds with HTTP 401 and stores nothing

### Requirement: Cash delivery validation

The system SHALL require a positive integer amount in Chilean pesos, an existing emergency and an optional free-text note. Zero, negative, fractional or missing amounts MUST be rejected with HTTP 400, and an unknown emergency MUST return HTTP 404.

#### Scenario: Valid amount

- **WHEN** an administrator records 180,000 CLP for an existing emergency
- **THEN** the system accepts the amount and stores it as 180,000 CLP

#### Scenario: Invalid amount

- **WHEN** an administrator submits zero, a negative amount, a fractional amount or no amount
- **THEN** the system responds with HTTP 400 and stores nothing

#### Scenario: Unknown emergency

- **WHEN** an administrator records cash against an emergency identifier that does not exist
- **THEN** the system responds with HTTP 404 and stores nothing

### Requirement: Append-only cash ledger

Every cash delivery SHALL be stored as an append-only row carrying the emergency code, amount in CLP, optional note, author and creation timestamp. Rows MUST NOT be edited or deleted; the v1 API exposes no update or delete operation. A future correction feature MUST add a new row rather than mutate the original.

#### Scenario: Cash row is persisted

- **WHEN** an administrator records a cash delivery
- **THEN** a row exists with the emergency code, amount, author and timestamp

#### Scenario: No destructive edit

- **WHEN** a cash delivery was recorded incorrectly
- **THEN** the original row remains unchanged and no update or delete operation is available

### Requirement: State and stock independence

Recording cash MUST NOT change the emergency state, create a stock movement, or change any stock item quantity.

#### Scenario: State untouched

- **WHEN** an administrator records cash on a `recibida` emergency
- **THEN** the emergency remains in state `recibida`

#### Scenario: Stock untouched

- **WHEN** an administrator records cash
- **THEN** no stock movement is created and every stock quantity is unchanged

### Requirement: Mixed aid on one record

The system SHALL allow cash aid to be recorded on an emergency of any help type. A single emergency SHALL be able to have both product deliveries and cash deliveries, and both MUST remain attributed to that emergency's help type for reporting.

#### Scenario: Cash on a non-money need

- **WHEN** an administrator records cash on an `alimentos` emergency
- **THEN** the cash delivery is accepted and remains attributed to `alimentos`

#### Scenario: Products and cash together

- **WHEN** an emergency has product deliveries and later receives cash
- **THEN** both the product lines and the cash delivery exist for the same emergency

### Requirement: Chilean peso precision

Cash amounts SHALL be integer Chilean pesos with no decimal places. The system MUST NOT accept or store fractional pesos.

#### Scenario: Integer pesos

- **WHEN** an administrator records 180,000 CLP
- **THEN** the stored amount is exactly 180,000

#### Scenario: Fractional pesos

- **WHEN** an administrator submits 180,000.50 CLP
- **THEN** the system responds with HTTP 400 and stores nothing
