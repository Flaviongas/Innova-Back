# Panic Safety Specification

## Purpose

Ensures that malformed or hostile requests cannot abort the service, and that
panic paths in the codebase are caught by the build instead of reaching
production.

## Requirements

### Requirement: Panic-free request handling

The service MUST reject malformed input with a JSON error response and MUST
remain available afterwards. A request MUST NOT terminate the process, whether
the input is invalid JSON, a malformed authorization header, an invalid path
identifier, an invalid role value or an unknown route.

#### Scenario: Malformed JSON body

- **WHEN** a client sends a body that is not valid JSON to an endpoint expecting JSON
- **THEN** the service responds with HTTP 400 and a JSON error message
- **THEN** a subsequent health request still succeeds

#### Scenario: Malformed authorization header

- **WHEN** a client sends an authorization header that is not a valid bearer token
- **THEN** the service responds with HTTP 401 and a JSON error message
- **THEN** the service remains available for other requests

#### Scenario: Invalid path value

- **WHEN** a client sends a non-numeric or out-of-range identifier where a numeric account identifier is expected
- **THEN** the service responds with a 4xx JSON error and does not abort the process

### Requirement: Compile-time panic gate

Designated pure synchronous helpers that parse or validate untrusted input MUST
be annotated with `#[no_panic]` in production builds, and a linked production
build MUST fail when the compiler cannot prove one of them panic-free. Helpers
that call third-party cryptographic or heap-allocating code are excluded because
their panic paths cannot be proven; they remain covered by the lint gate and
runtime tests. Asynchronous handlers and debug/test builds are also excluded.

#### Scenario: Panic path introduced

- **WHEN** a designated helper gains an operation that can panic, such as unchecked indexing or a `panic!` path
- **THEN** a linked production build fails and identifies the offending function

#### Scenario: Clean panic-free tree

- **WHEN** the designated helpers contain no panic paths
- **THEN** `cargo build --release` completes and produces the service binary

### Requirement: Deny-level lint gate

The project MUST enforce Clippy's `pedantic` and `nursery` groups together with
the configured panic-family lints at deny level. A violation MUST fail the lint
command. Any suppression MUST be local and justified.

#### Scenario: New lint violation

- **WHEN** code introduces a warning from the configured lint set
- **THEN** `cargo clippy --all-targets -- -D warnings` exits unsuccessfully

#### Scenario: Clean lint tree

- **WHEN** the configured lint set reports no findings
- **THEN** `cargo clippy --all-targets -- -D warnings` completes successfully
