# Design

## Context

See `proposal.md` for motivation and `specs/emergency-tracking/spec.md` for the
behavior contract.

Innova-Back is a Rust service on Cot 0.8 with SQLite, bearer-token auth and
role guards (`require_admin`), JSON errors, a deny-level Clippy policy and a
`no-panic` gate on pure helpers. The new capability adds the first anonymous
domain read alongside the existing admin-only patterns.

## Goals / Non-Goals

**Goals:**

- Reuse the existing admin guard, JSON error shape and test style.
- Keep the public lookup free of personal data by construction, not redaction.
- Keep codes human-usable over phone and paper.
- Keep the schema portable through Cot's ORM.

**Non-Goals:**

- Per-family records or beneficiary data.
- Enforced state-transition order or record ownership.
- Document/acta tracking, stock integration, notifications.
- Search, filtering or pagination beyond a plain admin list for v1.

## Decisions

### One `Emergency` model, event-level, no PII columns

Fields: `code` (unique), `category`, `help_type`, `title`, `state`,
`created_by` (admin user id), `created_at`, `updated_at`. No name, RUT,
address, amount or observation columns exist, so the public view cannot leak
them even by bug — there is nothing to select.

*Alternative considered:* storing beneficiary data with admin-only columns.
Rejected per the user's decision; it would require a redaction audit on the
public endpoint from day one.

### Closed string sets, not tables or free text

Category (`incendio`, `terremoto`, `inundacion`, `temporal`, `otro`) and help
type (`alimentos`, `higiene`, `abrigo`, `dinero`, `materiales`, `otro`) are
validated strings. A category table adds joins and admin UI for a list that
changes rarely; free text guarantees spelling drift within weeks.

### Three states as plain strings with a small wrapper

`recibida`, `en_proceso`, `entregada`, following the existing `Role`
pattern: stored as strings, exposed through a parsing wrapper. No transition
table in v1 — any admin may set any state, and the initial state is selectable
to support registering already-delivered urgent aid.

*Alternative considered:* enforcing `recibida → en_proceso → entregada`.
Rejected: the interview documents urgent warehouse deliveries happening before
paperwork, so creation must admit `entregada` directly and corrections must be
possible.

### Short prefixed codes with forgiving lookup

Format `TMO-XXXX-XXXX` over Crockford Base32 (8 random chars, ~40 bits),
generated with the existing `rand` dependency and retried on unique-constraint
collision. The prefix distinguishes codes from the 64-hex auth tokens. Lookup
normalizes to uppercase and strips spaces/hyphens before matching, so codes
read over the phone work.

*Alternative considered:* UUID v4. Untypable from paper; overkill given the
view holds no sensitive data.

*Alternative considered:* sequential codes (`EM-0001`). Leaks volume and is
trivially enumerable.

### Title with light abuse validation

`title` (3–120 chars) is the recognition string ("Incendio calle Prat").
Validation rejects RUT-like (`12.345.678-9`) and phone-like (8+ digit runs)
patterns as a backstop against admins pasting identifiers into a public field.
This is a heuristic, not a guarantee — the documented convention is "event
description, never a person."

### Routes follow existing conventions

Admin writes under `/api/admin/emergencies` with `require_admin` (POST create,
GET list, PATCH fields, PATCH state). Public read at `GET
/api/emergencies/lookup?code=...` with no extractor-based rejection: an
unknown or malformed code returns 404 JSON, never a stack trace, satisfying the
existing `panic-safety` behavior. Method routing gives 405 for free, as today.

### `#[no_panic]` on taxonomy parsing and validation

Category, help type and state parsing, title checks and role helpers are pure
string helpers — the same shape as the current validators, which already pass
the release link gate. DB-touching handlers stay under Clippy plus integration
tests. The annotations use the existing
`cfg_attr(not(debug_assertions), …)` pattern so dev and test builds link
normally.

Two helpers are deliberately excluded. `hash_token` calls BLAKE3 and then
hex-encodes into a `String`; both the third-party hash and the allocation
retain panic paths the linker cannot prove away. `normalize_code` rebuilds the
canonical hyphenated code into a fresh `String` and fails the gate for the same
allocation reason. Both stay under the lint gate and unit tests instead;
annotating them would either fail the build or require an `unsafe` assertion,
which is not acceptable.

## Risks / Trade-offs

- **Event-level state hides per-family differences** → Two families under one
  event at different stages share one state. Mitigation: one record per
  help type; per-family tracking is an explicit non-goal for v1.
- **Title may indirectly identify a household** → An exact address plus a rare
  category narrows down who was affected. Mitigation: RUT/phone-pattern
  rejection plus admin guidance toward event descriptions; add coarse
  macrosector field later if addresses prove problematic.
- **Code enumeration** → 40 bits is guessable with sustained automated probing.
  Mitigation: no bulk public endpoint, 404s carry no oracle beyond
  existence, and the view is non-sensitive by construction. Add rate limiting
  before any public campaign.
- **Code sharing** → A family may share its code. Accepted: the view contains
  nothing sensitive, so sharing is harmless.
- **Unenforced transitions** → States can be set inconsistently. Accepted for
  v1; the audit need is noted but no history table is built yet.

## Migration Plan

1. Deploy; Cot applies the migration creating `innova_back__emergency`
   (code unique index) alongside existing tables.
2. Verify: admin creates a record, public lookup returns it, unknown code
   returns 404 JSON, regular user gets 403 on admin routes.
3. Rollback: stop, deploy previous binary, drop the new table. No other data
   depends on it.

## Open Questions

None that block the spec or task breakdown. The deferred items (macro-sector
field, transition enforcement, history/audit, rate limiting) are recorded as
non-goals and risks above.
