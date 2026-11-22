# Proposal

## Why

Innova-Back needs a trustworthy account layer before any case or aid-management
feature can be exposed. Municipal staff must be identified, and destructive or
sensitive operations must be limited to administrators from the first release.
Without authentication and roles, the API cannot safely hold confidential social
data.

## What Changes

- Add a JSON authentication API with registration, login, logout and
  current-account lookup.
- Issue opaque 256-bit bearer tokens. Store only a BLAKE3 hash of each token and
  revoke the current token on logout.
- Add an application profile linked to Cot's authentication user, holding the
  display name, role (`admin` or `user`) and activation state.
- Make public registration always create `user` accounts.
- Bootstrap an initial administrator on first boot from `ADMIN_USERNAME`,
  `ADMIN_PASSWORD` and `ADMIN_DISPLAY_NAME`, with development defaults.
- Add admin-only endpoints to list accounts, show account statistics, change
  roles and activate/deactivate accounts.
- Forbid administrators from changing their own role or deactivating their own
  account.
- Revoke every token when an account is deactivated, so reactivation requires a
  new login.
- Return all errors as JSON with an appropriate HTTP status code.
- Adopt a deny-level Clippy policy covering `pedantic`, `nursery` and
  panic-family lints (`unwrap_used`, `expect_used`, `indexing_slicing`,
  `arithmetic_side_effects`, `panic`, `todo`, `unimplemented`, `exit`,
  `as_conversions` and related restrictions).
- Require `#[no_panic]` on designated synchronous panic-sensitive helpers and
  make a linked build fail when the compiler cannot prove they are panic-free.
- Keep the service API-only: no HTML templates, static assets or session
  cookies.
- Add the SQLite schema through Cot migrations, including the profile and API
  token tables.

No existing public API is removed, because this is the first authentication
layer.

## Capabilities

### New Capabilities

- `user-auth`: Account registration, credential verification, bearer-token
  issuance and revocation, and retrieval of the authenticated account.
- `access-control`: Role assignment, administrator-only account administration,
  account activation state, and authorization guardrails.
- `panic-safety`: Panic-free request handling, a compile-time panic gate for
  designated helpers, and a deny-level lint gate.

### Modified Capabilities

None. No existing capabilities are defined in this repository.

## Impact

- **API surface**: `POST /api/auth/register`, `POST /api/auth/login`,
  `POST /api/auth/logout`, `GET /api/me`, `GET /api/admin/users`,
  `GET /api/admin/stats`, `PATCH /api/admin/users/{id}/role`,
  `PATCH /api/admin/users/{id}/status`, plus `GET /` and `GET /api/health`.
- **Code**: `src/main.rs`, `src/api.rs`, `src/auth.rs`, `src/admin.rs`,
  `src/models.rs` and `src/migrations/`.
- **Data**: Cot authentication tables plus `innova_back__user_profile` and
  `innova_back__api_token`.
- **Dependencies**: Cot 0.8 with the SQLite and JSON features, `blake3`, `rand`,
  `hex`, `serde`, `chrono`, `no-panic`, and `email_address` pinned to 0.2.9 for
  Cot 0.8 compatibility.
- **Configuration**: SQLite database URL and the optional `ADMIN_*` bootstrap
  environment variables, plus Cargo lint configuration and build profiles
  required by `no-panic`.
- **Build gates**: `cargo clippy --all-targets -- -D warnings` and a linked
  build (`cargo build`, not `cargo check`) must both succeed.
- **Security posture**: Argon2 password hashing through Cot, hashed bearer
  tokens, immediate revocation on logout/deactivation. Token expiry, refresh,
  rate limiting, CORS and password recovery are explicitly out of scope for this
  change.
