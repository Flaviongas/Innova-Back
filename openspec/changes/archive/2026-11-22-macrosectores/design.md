# Design

## Context

See `proposal.md` for motivation and `specs/macrosectores/spec.md` for the
behavior contract.

Emergencies store `latitude`/`longitude` validated at write time. The lookup
consumes those same ranges, so no new validation logic is needed beyond
reusing the existing coordinate rules. The vendored file at
`public/data/macrosectores.geojson` was downloaded live from the municipal
ArcGIS FeatureServer as WGS84 GeoJSON (10 Polygon features, ~216 KB).

## Goals / Non-Goals

**Goals:**

- Zero new dependencies and zero runtime I/O for the dataset.
- One parsed copy shared by all three endpoints.
- Deterministic lookup semantics including holes and outside-everywhere.

**Non-Goals:**

- Auto-assigning macrosector on emergencies (follow-up change).
- Rural community mapping, geocoding, map rendering.
- Live re-fetching from ArcGIS; updates ship with the binary.

## Decisions

### Bake the file with `include_str!`

The 216 KB file becomes a `&'static str` at compile time. Single-binary
deploys keep working, there is no startup file-path configuration, and a
corrupt file fails the build or the startup parse — never a single request.
Republishing upstream means replacing the file and redeploying, which is
acceptable for boundaries that change on municipal timescales.

*Alternative considered:* reading from disk at startup. Adds path
configuration and a new failure mode for data that effectively never
changes.

### Parse once into an `Arc` shared struct

At startup (first request at the latest), parse into `Vec<Macrosector>` with
`id` (slugified `macrosect` name, e.g. `costanera-del-cautin`), `name`,
`area_km2`, `num_uveci`, `pob_total` and simplified `Vec<Ring>` polygons
stored behind an `Arc` shared by handlers. Only the fields the API exposes
are kept; Esri bookkeeping (`FID`, `Shape__*`) is dropped at parse time.

### Even-odd ray casting with holes

Standard ray-casting: inside the outer ring and not inside any hole ring
counts as contained. Boundary points resolve deterministically by the
arithmetic (no special-casing). Outside all polygons → `None`, surfaced as
an explicit JSON null with HTTP 200.

### Float arithmetic gets a documented allow

Ray casting needs float `+`, `-`, `*`, `/` on coordinates, and `f64` has no
checked arithmetic to satisfy `clippy::arithmetic_side_effects`. Inputs are
already range-validated WGS84 doubles, so overflow to infinity is not a
realistic input-driven failure. The lookup helper carries a narrow
`#[allow(clippy::arithmetic_side_effects)]` with this justification, while
all surrounding validation keeps the deny-level lints. The pure parsing and
slug helpers keep `#[no_panic]`; the geometric test itself is covered by
unit tests with known inside/outside points.

### All three endpoints public

The dataset's license is public query/download with attribution, so gating
behind bearer auth would contradict the source terms. The emergency lookup
endpoint is the existing precedent for anonymous reads. Attribution
("IDE Temuco / Municipalidad de Temuco") goes in `docs/routes.md` and
`README.md`.

## Risks / Trade-offs

- **Stale boundaries** → A municipal republication isn't picked up until
  redeploy. Mitigation: the file header records source URL and download
  date; a refresh is replacing one file.
- **Rural gaps** → Points outside all polygons return null, which callers
  must handle (matches the interview's note that rural community mapping
  differs). Mitigation: explicit null, never an error, documented.
- **Binary size** → +216 KB baked in. Negligible against dependencies.

## Migration Plan

1. Deploy; no migrations (no schema changes).
2. Verify: raw endpoint returns 10 features; list returns 10 sectors;
   locate inside CENTRO returns it; ocean point returns null; out-of-range
   coordinate returns 400.
3. Rollback: deploy previous binary. Nothing else depends on the new code.

## Open Questions

None.
