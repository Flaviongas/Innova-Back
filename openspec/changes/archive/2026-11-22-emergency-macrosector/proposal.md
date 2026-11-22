# Proposal

## Why

Emergencies store GPS coordinates but nothing links them to the 10 official
Temuco macrosectors, even though the municipal process reports and reasons
territorially (`proceso-interno-municipalidad.md`) and the lookup machinery
already exists (`macrosectores` capability). Deriving the sector at write time
makes every record reportable by territory without manual classification.

## What Changes

- Add a nullable `macrosector` field (sector id slug, e.g. `centro`) to
  emergency records.
- On `POST /api/admin/emergencies`: derive the sector from the submitted
  coordinates with the existing point-in-polygon lookup and store it
  (null when the point falls outside all sectors).
- On `PATCH /api/admin/emergencies/{id}`: when and only when the request
  changes `latitude` or `longitude`, re-derive the sector from the new
  coordinates. Edits that leave coordinates untouched keep the stored value.
- Surface `macrosector` (id or null) in the admin and public emergency views.
- Existing rows keep `macrosector: null`; no backfill. A resave with unchanged
  coordinates does not rewrite the stored value.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `emergency-tracking`: the record gains a derived, nullable `macrosector`
  assigned on create and on coordinate-changing edits; both views expose it.
  No change to states, codes, lookup semantics or roles.

## Impact

- **API surface**: no new routes, no changed routes. `POST`/`PATCH`
  `/api/admin/emergencies[/{id}]` gain derivation behavior; admin and public
  emergency views gain one nullable field.
- **Code**: `Emergency` model + migration column, derivation call in the two
  write paths, view fields, `docs/routes.md` + `README.md` updates.
- **Data**: new nullable `innova_back__emergency.macrosector` column. No
  backfill; pre-existing rows read as null.
- **Out of scope**: rural community mapping beyond the 10 polygons, map
  rendering, geocoding addresses, re-deriving on dataset refresh (a republish
  does not rewrite stored values).
