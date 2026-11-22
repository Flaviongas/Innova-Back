# User Authentication Specification

## Purpose

Allows municipal staff to create an account, prove their identity with
credentials, and use an opaque bearer token to access the API on subsequent
requests.

## Requirements

### Requirement: Public account registration

The system SHALL allow anyone to register an account by providing a username,
a display name and a password. The new account MUST receive the `user` role.

The username MUST contain 3 to 50 characters limited to ASCII letters, digits,
dot, underscore and hyphen. The display name MUST contain 2 to 100 characters.
The password MUST contain 8 to 128 characters.

#### Scenario: Successful registration

- **WHEN** a client submits a valid unused username, a display name and a password of at least 8 characters to the registration endpoint
- **THEN** the system creates an active account with role `user`
- **THEN** the system responds with HTTP 201, a bearer token and the public account data

#### Scenario: Duplicate username

- **WHEN** a client registers a username that already exists
- **THEN** the system responds with HTTP 409 and does not create another account

#### Scenario: Invalid registration data

- **WHEN** a client submits a username with forbidden characters, a display name outside 2 to 100 characters, or a password outside 8 to 128 characters
- **THEN** the system responds with HTTP 400 and a JSON error message
- **THEN** no account is created

### Requirement: Credential login

The system SHALL authenticate registered accounts by username and password.
Successful authentication MUST return a bearer token and the public account
data.

#### Scenario: Valid credentials

- **WHEN** an active account submits its correct username and password
- **THEN** the system responds with HTTP 200, a new bearer token and the public account data

#### Scenario: Invalid credentials

- **WHEN** a client submits an unknown username or an incorrect password
- **THEN** the system responds with HTTP 401 and a JSON error message
- **THEN** no token is issued

#### Scenario: Deactivated account

- **WHEN** a deactivated account submits its correct username and password
- **THEN** the system responds with HTTP 403 and a JSON error message
- **THEN** no token is issued

### Requirement: Bearer token authentication

Authenticated requests MUST carry an opaque bearer token in the
`Authorization` header. The system MUST store only a cryptographic hash of each
token, never the token itself.

#### Scenario: Valid token

- **WHEN** a request includes a valid bearer token for an active account
- **THEN** the system resolves the account and its current role for the request

#### Scenario: Missing or invalid token

- **WHEN** a protected endpoint receives no bearer token, a malformed header or an unknown token
- **THEN** the system responds with HTTP 401 and a JSON error message

#### Scenario: Deactivated account token

- **WHEN** a request uses a token belonging to an account that has since been deactivated
- **THEN** the system responds with HTTP 401 and does not authorize the request

### Requirement: Token revocation on logout

The system SHALL allow an authenticated account to revoke the token used for the
current request without affecting other sessions or devices.

#### Scenario: Successful logout

- **WHEN** an authenticated client sends its bearer token to the logout endpoint
- **THEN** the system revokes that token
- **THEN** the system responds with HTTP 204

#### Scenario: Reusing a revoked token

- **WHEN** a client reuses a token that was already revoked
- **THEN** the system responds with HTTP 401 on protected endpoints

### Requirement: Current account lookup

The system SHALL expose the authenticated account's public data through a
dedicated endpoint.

#### Scenario: Authenticated lookup

- **WHEN** an authenticated client requests the current account
- **THEN** the system responds with HTTP 200 and the account's identifier, username, display name, role, administrator flag and activation state

#### Scenario: Anonymous lookup

- **WHEN** an anonymous client requests the current account
- **THEN** the system responds with HTTP 401 and a JSON error message
