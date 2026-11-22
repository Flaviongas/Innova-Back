# Tasks

## 1. Static data and loading

- [x] 1.1 Verify `public/data/macrosectores.geojson` parses as a 10-feature WGS84 Polygon FeatureCollection with `macrosect`, `area_km2` and census fields; record the source URL and download date in a file header comment or companion note
- [x] 1.2 Implement startup loading (baked via `include_str!`, parsed once into a shared struct) with fail-fast validation of empty/malformed/no-polygon files, plus unit tests for each failure mode

## 2. Endpoints

- [x] 2.1 Implement `GET /api/geo/macrosectores` serving the vendored file bytes with a GeoJSON content type; verify byte-identical output
- [x] 2.2 Implement `GET /api/macrosectores` returning stable ids, names, areas and populations only; verify exactly 10 sectors and no Esri bookkeeping fields
- [x] 2.3 Implement even-odd ray casting with hole handling plus `GET /api/macrosectores/locate?lat=..&lng=..` returning the containing sector or explicit null; verify inside/outside/boundary cases with unit tests using known Temuco coordinates
- [x] 2.4 Reuse the existing coordinate range validation for lookup params (400 on out-of-range or non-numeric); annotate pure helpers with `#[no_panic]` and apply a narrow documented `allow` only to the float-arithmetic core; verify `cargo clippy --all-targets -- -D warnings` passes

## 3. Documentation and verification

- [x] 3.1 Update `docs/routes.md` and `README.md` with the three endpoints, shapes, the public-access rationale and the IDE Temuco attribution; verify the documented curl commands work against the running service
- [x] 3.2 Add an end-to-end test covering list contents, an inside lookup, an outside lookup returning null, and invalid coordinates returning 400
- [x] 3.3 Run `cargo test` and `cargo clippy --all-targets -- -D warnings`, verifying both complete successfully
- [x] 3.4 Run `cargo build --release` with zero `no-panic` errors, then run the manual flow on a fresh database: list sectors, locate a downtown point, locate an ocean point, and confirm the raw file serves

## Workflow follow-up

- Review the generated artifacts with the team before implementation.
- Archive the change after the review requirements are satisfied.
- Verify the archived specs under `openspec/specs/`.
