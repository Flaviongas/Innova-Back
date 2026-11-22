# Design

## Context

See `proposal.md` for motivation and `specs/user-auth/spec.md` plus
`specs/access-control/spec.md` for the behavior contract.

Innova-Back is a Rust service built on Cot 0.8, using Cot's ORM and SQLite. Cot
ships `DatabaseUser`, which stores a username and an Argon2 password hash, and
an optional session middleware for server-rendered applications. This service
is API-only and is expected to be consumed by a separate frontend or internal
clients.

## Goals / Non-Goals

**Goals:**

- Authenticate API requests without relying on browser cookies or a rendered UI.
- Reuse Cot's password hashing and user storage instead of reimplementing them.
- Keep authorization decisions server-side and evaluate the current role on
  every request.
- Make logout and account deactivation revoke access immediately.
- Keep the data model portable to a future PostgreSQL deployment through Cot's
  ORM.
- Enforce panic-family lints and prove designated synchronous helpers
  panic-free at link time.

**Non-Goals:**

- Token expiry, refresh tokens or scoped permissions.
- CORS, rate limiting or password recovery.
- Audit logging of administrative actions.
- Per-municipal-sector authorization; roles are global for now.
- Backfilling existing domain data, because no case-management data exists yet.
- Applying `#[no_panic]` to asynchronous handlers, which the macro does not
  support, to test builds, or to helpers whose third-party dependencies retain
  panic paths; proving the entire dependency graph panic-free is out of scope.

## Decisions

### Bearer tokens instead of Cot sessions

Cot's `AuthMiddleware` stores the authenticated user in a session cookie. That
model fits server-rendered pages but couples API clients to cookie behavior and
reintroduces CSRF concerns for state-changing requests. A bearer token is
explicit, works for native clients and survives without a session store.

*Alternative considered:* Cot session authentication. Rejected for this
API-only context; the session machinery would add configuration and cookie
constraints without improving the client contract.

*Alternative considered:* JWT access tokens. Rejected for the first iteration
because revocation is the key requirement and opaque database-backed tokens
make revocation trivial. JWTs would also add signing-key management before it is
needed.

### Opaque random tokens with hashed storage

Each login or registration generates 32 random bytes, hex-encoded into a
256-bit token. Only a BLAKE3 hash of the token is persisted in
`innova_back__api_token`. Lookup hashes the presented token and queries the
unique hash index.

The raw token is returned once to the client and is never stored by the server.
BLAKE3 is used as a fast, collision-resistant lookup hash; the token's entropy,
not password-style stretching, provides its security.

*Alternative considered:* storing raw tokens. Rejected because a database leak
would expose live credentials.

*Alternative considered:* Argon2 for token hashes. Unnecessary work on every
request; tokens already have 256 bits of entropy.

### Authentication as an optional extractor, guards in handlers

A custom `FromRequestHead` extractor reads the `Authorization: Bearer` header,
hashes the token, loads the token, user and profile, and yields an
`ApiSession` containing an optional `CurrentUser`. It deliberately returns an
anonymous session rather than an error when the header is missing or invalid.

Handlers then call `require_user` or `require_admin`, which produce a specific
JSON `ApiError` with 401 or 403. This keeps status selection in application code
and avoids leaking framework error pages.

*Alternative considered:* rejecting inside the extractor. That would couple
every protected route to one status code and make it harder to distinguish
"anonymous" from "not an administrator".

*Alternative considered:* middleware that rejects unauthenticated requests
globally. Public auth routes would need exclusions and the role check would
still need to be per-route.

### Profile table linked to Cot's authentication user

`UserProfile` stores `user_id` (unique), `display_name`, `role`, `active` and
`created_at`. `user_id` corresponds to `DatabaseUser::id()`. Cot's table is left
untouched, so password handling and future framework upgrades stay independent
from application fields.

*Alternative considered:* implementing a custom Cot `AuthBackend` and user type
that embeds the role. This adds a large trait surface and config wiring for a
small amount of data.

*Alternative considered:* adding columns to `DatabaseUser`. Not possible without
forking Cot's model.

Roles are stored as `admin` or `user` strings and exposed through a small `Role`
wrapper. This avoids hand-writing database conversion traits for an enum while
keeping invalid values impossible through the API.

### Per-request authorization and immediate revocation

The extractor loads the profile on every request. Promotion or demotion
therefore applies to tokens that were issued earlier. Deactivation is performed
in a transaction that flips `active` and deletes all of the user's tokens.
Reactivating the account does not restore revoked tokens; a new login is
required.

The guard for self-modification compares the authenticated user's identifier
with the target identifier before any write. This prevents an administrator from
locking themselves out.

### JSON extraction, method routing and error handling

Request bodies use Cot's `Json<T>` extractor with `serde` DTOs. Routes are
registered with `MethodRouter` (`get`, `post`, `patch`) so unsupported methods
return 405 without handler-level checks.

Domain errors are represented by `ApiError`, which renders
`{ "error": "..." }` with its status code. A project-level Cot error handler
does the same for framework errors (invalid JSON, unknown routes, unsupported
media types, internal errors). Internal errors are replaced by a generic
message so database details are not exposed.

### Bootstrap administrator inside startup

`App::init` runs inside a transaction, looks up the configured username, creates
the `DatabaseUser` and an `admin` profile when absent, and only repairs a
missing profile when the authentication user already exists. It never overwrites
an existing profile or password. Defaults are kept for local development and are
documented as unsafe for production.

### SQLite now, portable schema later

SQLite keeps local development and small deployments simple. Because all access
goes through Cot's ORM and migrations, switching the configured URL to
PostgreSQL is an operational change rather than a rewrite. The schema avoids
SQLite-specific types.

### Pin `email_address` to 0.2.9

Cot 0.8 declares a compatible range that resolves to `email_address` 0.2.10,
whose `Email::email()` returns `&str` instead of `String`, breaking Cot's build.
The project pins `email_address = 0.2.9` until Cot publishes a compatible
release. This is a temporary compatibility constraint and should be removed
after upgrading Cot.

### Deny-level Clippy policy

The workspace enables the `pedantic` and `nursery` groups at deny level with
priority `-1`, then denies the panic-family restrictions on top. The intended
configuration is:

```toml
[lints.clippy]
pedantic = { level = "deny", priority = -1 }
nursery = { level = "deny", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
indexing_slicing = "deny"
arithmetic_side_effects = "deny"
unreachable = "deny"
unimplemented = "deny"
unchecked_time_subtraction = "deny"
todo = "deny"
string_slice = "deny"
panic_in_result_fn = "deny"
panic = "deny"
exit = "deny"
as_conversions = "deny"
```

The request used `indexing slicing` (a typo) and ran
`unchecked_time_subtraction` onto the same line as `unimplemented`; the design
normalizes both. The panic-family names are Clippy restriction lints, so they
stay under `[lints.clippy]`.

`nursery` lints are allowed to change between Clippy releases. To keep the
build reproducible, the project pins the toolchain or records the Clippy version
used in CI. Legitimate exceptions, such as generated code from Cot derive
macros, are handled with the narrowest possible `#[allow(...)]` at the item or
module where the finding occurs, with a comment explaining why. Broad
`#![allow(clippy::all)]` or crate-level allow lists defeat the purpose and are
not acceptable for hand-written code.

### Compile-time panic proof with `no-panic`

`no-panic` provides `#[no_panic]`, which makes the linker fail when a function
retains a panic landing pad. It is applied to pure synchronous helpers that
handle untrusted input: bearer-value parsing, role parsing and the registration
validation helpers. It cannot be applied to async handlers, because the macro
rejects `async fn`; those handlers are covered by the deny-level lints and
integration tests instead.

Two helpers are deliberately excluded. `hash_token` calls BLAKE3 and then
hex-encodes into a `String`; both the third-party hash and the allocation retain
panic paths that the linker cannot prove away. `bearer_token` is a thin adapter
over HTTP header extraction and delegates the actual parsing to the annotated
`bearer_token_value`. Both remain covered by the lint gate and the token unit
tests. Annotating them would either fail the build or require an `unsafe`
assertion that BLAKE3 never panics, which is not acceptable for security code.

Because detection happens at link time, `cargo check` does not exercise the
gate. Verification uses `cargo build --release`. Thin LTO was insufficient for
the linker to prove the validators, so release uses fat LTO with a single codegen
unit, and the development profile uses `opt-level = 1`. The annotations are
enabled only when `debug_assertions` is off, so `cargo run` and `cargo test`
link normally while the production build keeps the gate. The crate keeps
`panic = "unwind"` so detection remains meaningful.

*Alternative considered:* relying only on `#[deny(clippy::panic)]` and tests.
Rejected because macro-generated panics and compiler-inserted bounds checks can
escape lint inspection; the link-time proof covers codegen, not just syntax.

*Alternative considered:* annotating async handlers. Not possible with the
current macro; document the limitation rather than claiming coverage that does
not exist.

*Alternative considered:* replacing BLAKE3 with a hand-written panic-free hash to
satisfy the linker. Rejected: audited cryptography is more important than a
tooling guarantee, and a custom hash would be a security regression.

*Alternative considered:* `panic = "abort"`. Rejected for the verification
build because `no-panic` is inert in abort builds; it remains an option for
final production artifacts after verification.

Some `nursery` cargo lints, such as duplicate versions in the transitive
dependency graph, cannot be fixed from application code. Those entries are
documented and narrowly allowed at the workspace level, while all
panic-family lints remain unconditionally denied.

## Risks / Trade-offs

- **Tokens never expire** → A stolen token remains valid until logout or
  deactivation. Mitigation: tokens are high-entropy and hashed at rest; expiry
  and refresh are the next security increment.
- **No login rate limiting** → An attacker can attempt passwords repeatedly.
  Mitigation: Argon2 raises the cost of each attempt; add per-IP/account rate
  limiting before public exposure.
- **No CORS configuration** → A browser frontend on another origin cannot call
  the API yet. Mitigation: serve through the same origin or a reverse proxy, and
  add explicit allowed origins with credentialed requests disabled.
- **Token rows accumulate** → Each login creates a row with no automatic
  cleanup. Mitigation: add expiry and a periodic cleanup job with the token
  lifecycle work.
- **No audit trail** → Role and status changes are not attributable after the
  fact beyond server logs. Mitigation: add an administrative audit table before
  production use.
- **Deactivation is disruptive** → All devices are logged out at once.
  Accepted: prompt revocation is the desired security behavior.
- **Framework pin** → `email_address` must be revisited when Cot updates.
  Mitigation: remove the pin after confirming Cot builds against 0.2.10+.
- **Strict lints fight macro-generated code** → Cot derives and Askama-style
  expansions can produce pedantic or nursery findings in local code.
  Mitigation: apply narrowly scoped, documented allows only where the generated
  code is outside our control; do not relax the panic-family lints.
- **`no-panic` does not cover async handlers** → The most exposed request paths
  cannot use the attribute. Mitigation: keep the handlers small, validate before
  arithmetic or slicing, enforce the deny-level lints and cover failure paths
  with integration tests.
- **`no-panic` cannot audit third-party crypto or heap allocation** →
  `hash_token` remains outside the link-time gate. Mitigation: keep token tests,
  lint coverage and the BLAKE3 dependency current; do not weaken hashing to chase
  a tooling guarantee.
- **Panic detection depends on linking** → `cargo check` and `cargo clippy`
  never invoke the linker, so they cannot prove panic freedom. Mitigation: make
  `cargo build --release` an explicit gate in CI and in the task checklist.
- **Optimization-sensitive proofs** → A helper may be provably panic-free only
  with optimization, failing debug builds. Mitigation: add `opt-level = 1` for
  the development profile and thin LTO for release only if required.

## Migration Plan

1. Deploy the new binary; Cot applies the new migrations automatically:
   `innova_back__user_profile` and `innova_back__api_token`, alongside Cot's
   authentication tables.
2. Set `ADMIN_USERNAME`, `ADMIN_PASSWORD` and optionally `ADMIN_DISPLAY_NAME`
   before the first startup in any shared environment.
3. Verify `GET /api/health`, register a disposable user, and confirm that admin
   endpoints reject that user with 403.
4. Rollback: stop the service, deploy the previous binary and drop the two new
   tables. No existing domain data depends on them. Tokens are invalidated by
   the rollback, and users must register again after a subsequent redeploy.

## Open Questions

- Which frontend origin or origins will need CORS once the client exists?
- What token lifetime and refresh policy should replace the current
  non-expiring tokens?
