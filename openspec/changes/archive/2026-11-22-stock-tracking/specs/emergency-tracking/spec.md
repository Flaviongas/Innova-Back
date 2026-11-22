# Spec Delta

## MODIFIED Requirements

### Requirement: Public lookup by code

The system SHALL expose an unauthenticated endpoint that returns the event
view for a valid code: code, category, help type, title, address, latitude,
longitude, delivered lines, state and timestamps. The view MUST NOT contain
personal data.

#### Scenario: Valid code

- **WHEN** an anonymous client requests the lookup endpoint with an existing code
- **THEN** the system responds with HTTP 200 and the code, category, help type, title, address, latitude, longitude, delivered lines, state and timestamps

#### Scenario: Unknown or malformed code

- **WHEN** an anonymous client requests the lookup endpoint with an unknown or malformed code
- **THEN** the system responds with HTTP 404 and a JSON error message
- **THEN** the service remains available for subsequent requests

### Requirement: Admin listing and editing

The system SHALL allow administrators to list emergency records and edit their
fields, including address and GPS coordinates. Any administrator MAY edit any
record; there is no record ownership.

#### Scenario: Administrator lists records

- **WHEN** an administrator requests the emergency list with a valid bearer token
- **THEN** the system responds with HTTP 200 and every record's code, category, help type, title, address, latitude, longitude, state and timestamps

#### Scenario: Regular user lists records

- **WHEN** a non-admin account requests the emergency list
- **THEN** the system responds with HTTP 403

#### Scenario: Administrator edits fields

- **WHEN** an administrator submits valid category, help type, title, address or coordinate changes for an existing record
- **THEN** the system responds with HTTP 200 and the updated record

## ADDED Requirements

### Requirement: Delivered-object lines

The system SHALL allow administrators to append delivered-object lines to an
emergency, each line naming a stock item and a positive quantity. Appending
lines MUST atomically decrement stock per line and create one `entrega`
movement per line linked to the emergency code.

#### Scenario: Successful handover recording

- **WHEN** an administrator appends lines for items with sufficient stock
- **THEN** the system responds with HTTP 200 and the updated record including the new lines
- **THEN** each item's quantity drops by the line quantity and one `entrega` movement per line exists

#### Scenario: Short stock rejects the whole write

- **WHEN** an administrator appends lines and any line exceeds its item's stock
- **THEN** the system responds with HTTP 400
- **THEN** no lines are recorded and no stock moves

#### Scenario: Invalid lines

- **WHEN** an administrator submits an unknown item, a non-positive quantity, or lines for a retired item
- **THEN** the system responds with HTTP 400 and nothing is recorded

#### Scenario: Public view shows delivered lines

- **WHEN** an anonymous client looks up an emergency with recorded lines
- **THEN** the response includes each line's item name and quantity

### Requirement: Deliveries are append-only and stateless

Recorded lines and movements MUST never be edited or deleted; corrections use
new compensating lines or manual `ajuste` movements. Recording delivered
objects MUST NOT change the emergency's state.

#### Scenario: State untouched by deliveries

- **WHEN** an administrator records delivered lines on a `recibida` emergency
- **THEN** the emergency remains in state `recibida` until an explicit state change moves it

#### Scenario: Correction via compensating line

- **WHEN** an administrator logged a wrong quantity
- **THEN** they record a new compensating line or manual `ajuste` movement; the original entries stay unchanged
