# Proposal

## Why

The municipal process works territorially: reports distinguish demand by
macrosector, and people recognize macrosectors better than unidad vecinal
codes (`proceso-interno-municipalidad.md`). Emergencies already store GPS
coordinates, but nothing maps a coordinate to its macrosector. Temuco's
municipality publishes the 10 official macrosector polygons as public open
data through IDE Temuco (ArcGIS FeatureServer, WGS84 GeoJSON, ~216 KB, query
and download allowed with attribution). Bundling that file turns coordinates
into sectors without a new external dependency.

## What Changes

- Vendor `public/data/macrosectores.geojson` (10 Polygon features, WGS84,
  verified live against the FeatureServer) and bake it into the binary.
- Add a raw GeoJSON endpoint so any client can fetch the same copy the
  frontend already has: `GET /api/geo/macrosectores`.
- Add a structured, unauthenticated list endpoint: `GET /api/macrosectores`
  returns each sector's stable id, name, area and census totals (no Esri
  bookkeeping fields).
- Add an unauthenticated point-in-polygon endpoint: `GET
  /api/macrosectores/locate?lat=..&lng=..` returns the containing sector or
  an explicit null when the point falls outside all 10 polygons (rural gaps
  and out-of-commune points).
- Parse and validate the file once at startup; fail fast with a clear error
  if it ever ships empty or malformed.
- Attribute the source (IDE Temuco / Municipalidad de Temuco) in docs, as
  the open-data license requires.

## Capabilities

### New Capabilities

- `macrosectores`: Static macrosector polygons served raw and structured,
  plus point-in-polygon sector lookup for GPS coordinates.

### Modified Capabilities

None. No existing capability's requirements change. Emergency records keep
their stored coordinates untouched; automatic macrosector assignment on
emergencies is an explicit follow-up, not part of this change.

## Impact

- **API surface**: `GET /api/geo/macrosectores`, `GET /api/macrosectores`,
  `GET /api/macrosectores/locate?lat=..&lng=..`. All public (open reference
  data, matching the dataset's public license).
- **Code**: new `src/macrosectores.rs` (loading, parsing, lookup, handlers,
  unit tests); routes in `src/main.rs`; `docs/routes.md` and `README.md`
  updates.
- **Data**: `public/data/macrosectores.geojson` vendored (~216 KB baked into
  the binary via `include_str!`). No database changes, no migrations.
- **Out of scope**: auto-assigning macrosector on emergency create/update,
  rural community mapping, map rendering, geocoding addresses, notifications.
