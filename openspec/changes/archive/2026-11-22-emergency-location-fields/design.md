# Design

## Context

See `proposal.md` for motivation and `specs/emergency-tracking/spec.md` for the
behavior contract. This change modifies the archived `emergency-tracking`
capability: the `Emergency` model gains location, validated on write and shown
in both views.

## Goals / Non-Goals

**Goals:**

- Store a human address plus machine-usable coordinates suitable for future
  macrosector inference.
- Keep validation total: no NaN/infinite or out-of-range coordinates reach the
  database or the public view.
- Keep the change additive to the existing endpoints and test style.

**Non-Goals:**

- Macrosector inference itself, map rendering, forward/reverse geocoding.
- Optional records: both fields are required at creation by user decision.
- Backfilling production rows: none exist yet for this new capability.

## Decisions

### Two `f64` columns, not a string or a composite type

`latitude` and `longitude` are stored as separate `f64` columns. Cot's ORM
supports `f64` directly, range checks are numeric comparisons, and a future
macrosector lookup can consume the numbers without parsing. A single
`"lat,lng"` string would push parsing into every reader.

*Alternative considered:* one text field. Rejected: parsing on read, no
numeric validation at the storage layer, harder future queries.

### Missing values are absent, not sentinel

Because both fields are required at creation and on edit when supplied, there
is no representation problem for missing data. Edit requests use
`Option<f64>` per field; `None` means unchanged. A supplied NaN or infinite
value is rejected with 400 — JSON numbers deserialize to `f64`, and `NaN`
comparisons are false, so an explicit `is_finite` check is required (a bare
range check would *pass* NaN since all comparisons return false).

### Address is plain validated text

`address` (3–200 chars) follows the same `Result<(), &'static str>` validator
pattern as titles, without the RUT/phone heuristic — street names legitimately
contain numbers. RUT-like content in an address field is a residual risk,
documented, not blocked: over-blocking real addresses is worse than the
marginal PII gain, and the field is public by decision.

### Both views expose location

The admin and public views gain identical `address`, `latitude`, `longitude`
fields. This matches the user's explicit visibility decision and keeps one
conversion path; the earlier "no redaction needed" property is preserved
because location of a public aid event is public by design.

### Migration adds non-nullable columns without defaults

The table is weeks old with no production rows carrying real data, so plain
`add_field` operations are safe. If a deployment with existing rows appeared,
the migration would fail rather than silently invent coordinates — that failure
is preferable to fabricated locations.

## Risks / Trade-offs

- **Exact addresses are identifying** → A rare category plus a street address
  narrows down the affected household. Accepted by explicit user decision;
  mitigation is convention (event-level description) plus the future
  macrosector field that can replace precise display.
- **NaN handling** → `serde_json` accepts `NaN`? No — JSON has no NaN literal,
  but `-1e999` deserializes to infinity in some parsers. Mitigation: explicit
  `is_finite` plus range checks on every write path.
- **f64 display** → Serialized coordinates may show floating noise
  (`-33.45678900000001`). Accepted for v1; rounding for display is a
  follow-up if it matters.

## Migration Plan

1. Deploy; Cot applies the migration adding `address`, `latitude`,
   `longitude` to `innova_back__emergency`.
2. Verify: create with valid location → 201; out-of-range latitude → 400;
   public lookup shows the three new fields.
3. Rollback: stop, deploy previous binary, drop the three columns. No other
   data depends on them.

## Open Questions

None.
