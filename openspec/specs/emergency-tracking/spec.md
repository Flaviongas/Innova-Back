# Emergency Tracking Specification

## Purpose

Lets municipal staff register emergency events and lets affected people check
the state of help online with a short code, replacing the current in-person
only inquiry described in the municipal process interview.

## Requirements
### Requirement: Admin emergency creation

The system SHALL allow administrators to create one emergency record per event
with a category, a help type, a human-readable title, an address, GPS
coordinates and an optional initial state. The system MUST generate a short
unique public code for each record. On creation the system SHALL derive the
record's macrosector from its coordinates and store the sector id, or null
when the point falls outside all sectors.

#### Scenario: Successful creation with defaults

- **WHEN** an administrator submits a valid category, help type, title, address and GPS coordinates without an initial state
- **THEN** the system creates the record in state `recibida`
- **THEN** the system responds with HTTP 201 and the record including its unique code

#### Scenario: Creation with an explicit initial state

- **WHEN** an administrator submits a valid record with an initial state of `en_proceso` or `entregada`, for aid already delivered urgently before registration
- **THEN** the system creates the record in the requested state
- **THEN** the system responds with HTTP 201 and the record including its unique code

#### Scenario: Creation inside a macrosector

- **WHEN** an administrator creates a record with coordinates inside the CENTRO polygon
- **THEN** the stored record carries the CENTRO sector id

#### Scenario: Creation outside every macrosector

- **WHEN** an administrator creates a record with coordinates outside all 10 polygons
- **THEN** the record is still created and its stored macrosector is null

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
view for a valid code: code, category, help type, title, address, latitude,
longitude, delivered lines, macrosector, state and timestamps. The view MUST
NOT contain personal data.

#### Scenario: Valid code

- **WHEN** an anonymous client requests the lookup endpoint with an existing code
- **THEN** the system responds with HTTP 200 and the code, category, help type, title, address, latitude, longitude, delivered lines, macrosector, state and timestamps

#### Scenario: Unknown or malformed code

- **WHEN** an anonymous client requests the lookup endpoint with an unknown or malformed code
- **THEN** the system responds with HTTP 404 and a JSON error message
- **THEN** the service remains available for subsequent requests
### Requirement: Admin listing and editing

The system SHALL allow administrators to list emergency records and edit their
fields, including address and GPS coordinates. Any administrator MAY edit any
record; there is no record ownership. Editing coordinates re-derives the stored
macrosector; edits that leave coordinates untouched keep it.

#### Scenario: Administrator lists records

- **WHEN** an administrator requests the emergency list with a valid bearer token
- **THEN** the system responds with HTTP 200 and every record's code, category, help type, title, address, latitude, longitude, macrosector, state and timestamps

#### Scenario: Regular user lists records

- **WHEN** a non-admin account requests the emergency list
- **THEN** the system responds with HTTP 403

#### Scenario: Administrator edits fields

- **WHEN** an administrator submits valid category, help type, title, address or coordinate changes for an existing record
- **THEN** the system responds with HTTP 200 and the updated record

#### Scenario: Coordinate edit re-derives the macrosector

- **WHEN** an administrator changes an emergency's coordinates to a point inside a different sector
- **THEN** the stored macrosector updates to the new sector id

#### Scenario: Non-coordinate edit preserves the macrosector

- **WHEN** an administrator changes only the title of an emergency
- **THEN** the stored macrosector is left unchanged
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
