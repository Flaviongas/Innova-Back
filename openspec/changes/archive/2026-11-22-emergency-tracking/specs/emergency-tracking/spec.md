# Spec Delta

## Purpose

Lets municipal staff register emergency events and lets affected people check
the state of help online with a short code, replacing the current in-person
only inquiry described in the municipal process interview.

## ADDED Requirements

### Requirement: Admin emergency creation

The system SHALL allow administrators to create one emergency record per event
with a category, a help type, a human-readable title and an optional initial
state. The system MUST generate a short unique public code for each record.

#### Scenario: Successful creation with defaults

- **WHEN** an administrator submits a valid category, help type and title without an initial state
- **THEN** the system creates the record in state `recibida`
- **THEN** the system responds with HTTP 201 and the record including its unique code

#### Scenario: Creation with an explicit initial state

- **WHEN** an administrator submits a valid record with an initial state of `en_proceso` or `entregada`, for aid already delivered urgently before registration
- **THEN** the system creates the record in the requested state
- **THEN** the system responds with HTTP 201 and the record including its unique code

#### Scenario: Regular user attempts creation

- **WHEN** a non-admin authenticated account submits an emergency creation request
- **THEN** the system responds with HTTP 403 and creates no record

#### Scenario: Anonymous creation attempt

- **WHEN** a client without a valid bearer token submits an emergency creation request
- **THEN** the system responds with HTTP 401 and creates no record

#### Scenario: Invalid category, help type or state

- **WHEN** an administrator submits a category, help type or initial state outside the closed sets
- **THEN** the system responds with HTTP 400 and creates no record

### Requirement: Emergency field validation

The category MUST come from the closed set `incendio`, `terremoto`,
`inundacion`, `temporal`, `otro`. The help type MUST come from the closed set
`alimentos`, `higiene`, `abrigo`, `dinero`, `materiales`, `otro`. The title
MUST contain 3 to 120 characters and MUST NOT contain content matching a Chilean
RUT pattern or a phone-number pattern.

#### Scenario: Invalid title

- **WHEN** an administrator submits a title shorter than 3 characters, longer than 120 characters, or containing RUT-like or phone-like content
- **THEN** the system responds with HTTP 400 and creates no record

#### Scenario: Multi-need event

- **WHEN** one event needs two different help types, such as food today and construction materials later
- **THEN** the administrator creates two records with two distinct codes, one per help type

### Requirement: Emergency state lifecycle

Every record SHALL hold exactly one state: `recibida`, `en_proceso` or
`entregada`. Any administrator MAY move any record to any of these states at
any time. The initial state at creation MAY be any of the three.

#### Scenario: Advance a record

- **WHEN** an administrator moves a record from `recibida` to `en_proceso`
- **THEN** the system responds with HTTP 200 and the updated record
- **THEN** the public lookup immediately reflects the new state

#### Scenario: Correct a record backwards

- **WHEN** an administrator moves a record from `entregada` back to `en_proceso`
- **THEN** the system responds with HTTP 200 and the updated record

#### Scenario: Invalid state value

- **WHEN** an administrator submits a state outside `recibida`, `en_proceso`, `entregada`
- **THEN** the system responds with HTTP 400 and leaves the record unchanged

#### Scenario: Unknown record

- **WHEN** an administrator targets a record identifier that does not exist
- **THEN** the system responds with HTTP 404

### Requirement: Short unique public code

Each record MUST carry a code of the form `TMO-XXXX-XXXX` using Crockford
Base32 without ambiguous characters, unique across all records. Lookup input
MUST be normalized to uppercase with spaces and hyphens ignored before matching.

#### Scenario: Code uniqueness

- **WHEN** two records are created
- **THEN** their codes differ

#### Scenario: Forgiving lookup input

- **WHEN** an anonymous client looks up `tmo x7k2 q9p4` for a record coded `TMO-X7K2-Q9P4`
- **THEN** the system resolves the same record

### Requirement: Public lookup by code

The system SHALL expose an unauthenticated endpoint that returns the event
view for a valid code: code, category, help type, title, state and timestamps.
The view MUST NOT contain personal data, and none is stored in v1.

#### Scenario: Valid code

- **WHEN** an anonymous client requests the lookup endpoint with an existing code
- **THEN** the system responds with HTTP 200 and the code, category, help type, title, state and timestamps

#### Scenario: Unknown or malformed code

- **WHEN** an anonymous client requests the lookup endpoint with an unknown or malformed code
- **THEN** the system responds with HTTP 404 and a JSON error message
- **THEN** the service remains available for subsequent requests

### Requirement: Admin listing and editing

The system SHALL allow administrators to list emergency records and edit their
fields. Any administrator MAY edit any record; there is no record ownership.

#### Scenario: Administrator lists records

- **WHEN** an administrator requests the emergency list with a valid bearer token
- **THEN** the system responds with HTTP 200 and every record's code, category, help type, title, state and timestamps

#### Scenario: Regular user lists records

- **WHEN** a non-admin account requests the emergency list
- **THEN** the system responds with HTTP 403

#### Scenario: Administrator edits fields

- **WHEN** an administrator submits valid category, help type or title changes for an existing record
- **THEN** the system responds with HTTP 200 and the updated record
