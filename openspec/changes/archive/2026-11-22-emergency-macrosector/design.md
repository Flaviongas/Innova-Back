# Design

## Context

See `proposal.md` for motivation and
`specs/emergency-tracking/spec.md` for the behavior contract.

Emergencies already store validated WGS84 coordinates; the `macrosectores`
capability already parses the 10 polygons once at startup and exposes
`locate`-equivalent logic behind `GET /api/macrosectores/locate`. This change
reuses that in-memory lookup on the two emergency write paths.

## Goals / Non-Goals

**Goals:**

- Derive the sector with the exact same geometry the public endpoint uses —
  one code path, no divergent semantics.
- Keep derivation synchronous inside the existing write transactions.
- Keep the stored value stable: it changes only when coordinates change.

**Non-Goals:**

- Backfilling pre-existing rows.
- Re-deriving stored values when the dataset is republished.
- Rural community mapping, map rendering, geocoding.

## Decisions

### Nullable `macrosector` text column holding the sector id

`Option<String>` storing the slug id (e.g. `centro`), null when the point
falls outside all polygons or when the row predates this change. The id —
not the display name — is stored so a future rename only touches the
dataset, never the rows. Views expose the stored id directly; clients
resolve display data through `GET /api/macrosectores`.

*Alternative considered:* storing the display name. Rejected: names are less
stable than ids and duplicate dataset content into every row.

### Derive on create, re-derive only on coordinate change

Creation always derives from the submitted coordinates. Edits re-derive if
and only if the request includes a new `latitude` or `longitude`; otherwise
the stored value is left untouched, even if the polygons changed since. This
gives admins a stable field they can reason about — it mirrors what was true
at write time, not a live view.

### Reuse the lookup helper, not the endpoint

The derivation calls the same in-memory sector list and point-in-polygon
function as the locate endpoint rather than issuing an internal HTTP call.
Same geometry, same ordering, zero HTTP overhead, and it stays inside the
write transaction.

### No migration backfill

Pre-existing rows keep null. A backfill would invent history the system
never recorded; admins can re-save records they care about, which
re-derives naturally.

## Risks / Trade-offs

- **Stale values after dataset republish** → Stored ids reflect the polygons
  at write time. Accepted: republish is rare and municipal; a future change
  can add an explicit re-derive pass if needed.
- **Nulls in reports** → Out-of-commune and legacy rows report no sector.
  Accepted: null is honest; aggregates must handle it.
- **Lookup cost per write** → Ten polygons, one point: negligible.

## Migration Plan

1. Deploy; Cot applies the migration adding nullable
   `innova_back__emergency.macrosector`.
2. Verify: create inside CENTRO → stored id `centro`; create in the ocean →
   null; edit title only → unchanged; edit coordinates → re-derived.
3. Rollback: stop, deploy previous binary, drop the column. No other data
   depends on it.

## Open Questions

None.
