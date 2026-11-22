# Spec Delta

## MODIFIED Requirements

### Requirement: Admin emergency creation

The system SHALL allow administrators to create one emergency record per event
with a category, a help type, a human-readable title, an address, GPS
coordinates and an optional initial state. The system MUST generate a short
unique public code for each record.

#### Scenario: Successful creation with defaults

- **WHEN** an administrator submits a valid category, help type, title, address and GPS coordinates without an initial state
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

#### Scenario: Invalid address or coordinates

- **WHEN** an administrator submits an address outside 3 to 200 characters, a latitude outside −90 to 90, or a longitude outside −180 to 180
- **THEN** the system responds with HTTP 400 and creates no record

### Requirement: Emergency field validation

The category MUST come from the closed set `incendio`, `terremoto`,
`inundacion`, `temporal`, `otro`. The help type MUST come from the closed set
`alimentos`, `higiene`, `abrigo`, `dinero`, `materiales`, `otro`. The title
MUST contain 3 to 120 characters and MUST NOT contain content matching a Chilean
RUT pattern or a phone-number pattern. The address MUST contain 3 to 200
characters. The latitude MUST be between −90 and 90 and the longitude between
−180 and 180.

#### Scenario: Invalid title

- **WHEN** an administrator submits a title shorter than 3 characters, longer than 120 characters, or containing RUT-like or phone-like content
- **THEN** the system responds with HTTP 400 and creates no record

#### Scenario: Invalid address

- **WHEN** an administrator submits an address shorter than 3 characters or longer than 200 characters
- **THEN** the system responds with HTTP 400 and creates no record

#### Scenario: Out-of-range coordinates

- **WHEN** an administrator submits a latitude outside −90 to 90 or a longitude outside −180 to 180
- **THEN** the system responds with HTTP 400 and creates no record

#### Scenario: Multi-need event

- **WHEN** one event needs two different help types, such as food today and construction materials later
- **THEN** the administrator creates two records with two distinct codes, one per help type

### Requirement: Public lookup by code

The system SHALL expose an unauthenticated endpoint that returns the event
view for a valid code: code, category, help type, title, address, latitude,
longitude, state and timestamps. The view MUST NOT contain personal data.

#### Scenario: Valid code

- **WHEN** an anonymous client requests the lookup endpoint with an existing code
- **THEN** the system responds with HTTP 200 and the code, category, help type, title, address, latitude, longitude, state and timestamps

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
