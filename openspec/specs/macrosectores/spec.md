# Macrosector Specification

## Purpose

Gives the backend Temuco's 10 official macrosector polygons as static data,
so coordinates can be resolved to the sector names the municipality reports
and residents recognize.

## Requirements

### Requirement: Raw GeoJSON serving

The system SHALL expose the vendored macrosector file unchanged at an
unauthenticated endpoint, so any client can fetch the exact copy used for
lookup.

#### Scenario: Fetch the file

- **WHEN** an anonymous client requests the raw GeoJSON endpoint
- **THEN** the system responds with HTTP 200, a GeoJSON FeatureCollection of 10 Polygon features in WGS84 and a JSON content type

### Requirement: Structured sector list

The system SHALL expose an unauthenticated endpoint listing every sector
with a stable id, name, area in km² and total population. Esri bookkeeping
fields MUST NOT appear in the response.

#### Scenario: List sectors

- **WHEN** an anonymous client requests the sector list
- **THEN** the system responds with HTTP 200 and exactly the 10 official sectors, each with id, name, area and population

### Requirement: Point-in-polygon lookup

The system SHALL resolve GPS coordinates to the containing macrosector. A
point inside a sector's polygon (and not inside any of its holes) resolves
to that sector. A point outside all 10 polygons resolves to an explicit
null — never an error — since rural gaps and out-of-commune points are
legitimate inputs.

#### Scenario: Point inside a sector

- **WHEN** an anonymous client looks up coordinates inside the CENTRO polygon
- **THEN** the system responds with HTTP 200 and that sector's id and name

#### Scenario: Point outside every sector

- **WHEN** an anonymous client looks up coordinates in the ocean or far outside Temuco
- **THEN** the system responds with HTTP 200 and a null sector

#### Scenario: Invalid coordinates

- **WHEN** an anonymous client submits a latitude outside −90 to 90, a longitude outside −180 to 180, or non-numeric values
- **THEN** the system responds with HTTP 400 and a JSON error message

### Requirement: Startup validation

The system SHALL parse and validate the vendored file once at startup and
fail fast with a clear error if it is empty, malformed or contains no
polygons.

#### Scenario: Valid bundled file

- **WHEN** the service starts with the verified file
- **THEN** all three endpoints answer correctly without re-reading the file per request

#### Scenario: Corrupt bundled file

- **WHEN** the file is empty or not valid GeoJSON at build time
- **THEN** the service refuses to start with an error naming the file
