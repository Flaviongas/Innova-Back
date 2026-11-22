# Proposal

## Why

Emergency records currently carry no location: identification relies on a
free-text title, which cannot support the planned macrosector inference. The
municipal process works territorially (macrosectors, unidades vecinales), so
records need a stored address plus machine-usable GPS coordinates from which
the macrosector can later be derived.

## What Changes

- Add two required fields to emergency creation: `address` (free text, 3–200
  characters) and GPS coordinates as separate `latitude`/`longitude` decimal
  numbers.
- Validate ranges: latitude −90..90, longitude −180..180. Out-of-range or
  non-numeric values are rejected with HTTP 400 and create no record.
- Allow the same two fields on the admin edit endpoint.
- Include `address`, `latitude` and `longitude` in both the admin view and the
  public code lookup view. No redaction: the event location is treated as
  public information for the affected area, consistent with the earlier
  decision to show the full event view.
- Add the columns through a Cot migration; update `docs/routes.md` and
  `README.md`; extend unit and end-to-end tests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `emergency-tracking`: the record gains required `address`, `latitude` and
  `longitude`; creation and edit validation cover them; both list/lookup views
  expose them.

## Impact

- **API surface**: `POST /api/admin/emergencies`, `PATCH
  /api/admin/emergencies/{id}` and `GET /api/emergencies/lookup` gain the
  three fields. No new routes.
- **Code**: `src/models.rs` (`Emergency` + storage), `src/emergencies.rs`
  (validation, views, handlers, tests), one migration, `src/tests.rs`.
- **Data**: new `innova_back__emergency` columns `address` (text),
  `latitude`/`longitude` (float). Existing rows: none in production (the
  capability is new and no deployment with data exists yet), so no backfill is
  required. If rows did exist, the migration would fail on non-nullable
  columns without defaults — accepted, documented in design.
- **Out of scope**: macrosector inference itself, map rendering, address
  geocoding, optional/location-less records.
