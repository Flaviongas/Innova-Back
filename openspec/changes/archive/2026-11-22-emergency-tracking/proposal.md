# Proposal

## Why

Today there is no online way for an affected person to check the state of
municipal help: according to the interview in
`proceso-interno-municipalidad.md`, beneficiaries must ask in person at the
Municipality. Staff also lack a standardized intake record — cases arrive by
phone, email or WhatsApp with no common form. This change introduces the first
domain object beyond accounts: an admin-created emergency record with a short
public code, so a family can check the state of help without an account while
all personal data stays out of the system entirely.

## What Changes

- Add an admin-only emergency creation endpoint (the "form" as a JSON
  contract): category, help type, human-readable title, and optional initial
  state. The system generates a short unique public code (`TMO-XXXX-XXXX`).
- Model one record per **event** (not per family). One help type per record; a
  multi-need event is represented as multiple records.
- Track exactly three states: `recibida`, `en_proceso`, `entregada`. Any admin
  may create records and move any record between states; no ownership and no
  enforced transition order in v1. The initial state is selectable at creation
  to support registering aid that was already delivered urgently before the
  paperwork.
- Add a **public, unauthenticated** lookup endpoint by code that returns the
  full event view: code, category, help type, title, state and timestamps. No
  personal data is stored in v1, so there is nothing to redact.
- Validate category and help type against closed string sets; validate the
  title for length and reject content that looks like a RUT or phone number.
- Normalize lookup codes on input (uppercase, strip spaces and hyphens) so
  codes read over the phone work.
- Return all errors as JSON, consistent with the existing API error shape.
- Add the SQLite schema through Cot migrations, update `docs/routes.md`, and
  cover the new behavior with unit and end-to-end tests following the existing
  `tests.rs` style.

## Capabilities

### New Capabilities

- `emergency-tracking`: Event-level emergency records with category, help
  type, title and lifecycle state; short unique public codes; admin creation
  and state management; unauthenticated public lookup by code.

### Modified Capabilities

None. Existing capabilities (`user-auth`, `access-control`, `panic-safety`)
are unchanged in their requirements, though the new public endpoint must
satisfy the existing `panic-safety` behavior (malformed input → 4xx JSON, the
service stays up).

## Impact

- **API surface**: `POST /api/admin/emergencies`, `GET /api/admin/emergencies`,
  `PATCH /api/admin/emergencies/{id}` (fields), `PATCH
  /api/admin/emergencies/{id}/state` (state), `GET
  /api/emergencies/lookup?code=...` (public).
- **Code**: new model plus admin/public handlers following the existing
  `src/models.rs`, `src/admin.rs`, `src/api.rs` patterns; new routes in
  `src/main.rs`; new migration; `docs/routes.md` and `README.md` updates.
- **Data**: new `innova_back__emergency` table (code unique). No PII columns.
- **Security posture**: anonymous read of non-sensitive domain data — a first
  for this API. Enumeration mitigated by ~40 bits of code entropy and no bulk
  public endpoint. The public view contains no names, RUTs, addresses,
  amounts or observations by construction.
- **Out of scope**: per-family records, beneficiary personal data, enforced
  state-transition order, record ownership, document/acta tracking, stock
  integration, notifications, token expiry changes.
