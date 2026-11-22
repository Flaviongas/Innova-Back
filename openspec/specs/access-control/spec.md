# Access Control Specification

## Purpose

Separates administrator capabilities from regular staff accounts so that only
authorized people can inspect accounts, change roles or enable and disable
access to the municipal system.

## Requirements

### Requirement: Account role model

Every account SHALL have exactly one role: `admin` or `user`. Public
registration MUST always produce `user`. The role MUST be evaluated on every
authenticated request so changes take effect immediately, including for tokens
issued before the change.

#### Scenario: New account role

- **WHEN** an account is created through public registration
- **THEN** its role is `user`

#### Scenario: Role change with an existing token

- **WHEN** an administrator promotes or demotes an account that already holds a bearer token
- **THEN** the next request made with that token is authorized according to the new role

### Requirement: Administrator-only account listing

The system SHALL allow only administrators to list application accounts.

#### Scenario: Administrator lists accounts

- **WHEN** an administrator requests the account list with a valid bearer token
- **THEN** the system responds with HTTP 200 and every account's identifier, username, display name, role, administrator flag and activation state
- **THEN** administrators are ordered before regular users

#### Scenario: Regular user lists accounts

- **WHEN** a `user` requests the account list with a valid bearer token
- **THEN** the system responds with HTTP 403 and a JSON error message

#### Scenario: Anonymous account listing

- **WHEN** a client without a valid bearer token requests the account list
- **THEN** the system responds with HTTP 401 and a JSON error message

### Requirement: Administrator-only account statistics

The system SHALL allow only administrators to read aggregate account counters.

#### Scenario: Administrator reads statistics

- **WHEN** an administrator requests account statistics
- **THEN** the system responds with HTTP 200 and the total, administrator, active and disabled counts

#### Scenario: Regular user reads statistics

- **WHEN** a `user` requests account statistics
- **THEN** the system responds with HTTP 403 and a JSON error message

### Requirement: Role administration

The system SHALL allow administrators to change another account's role to
`admin` or `user`. Invalid role values MUST be rejected without modifying the
account.

#### Scenario: Promote an account

- **WHEN** an administrator sets another account's role to `admin`
- **THEN** the system responds with HTTP 200 and the updated account data
- **THEN** the account can use administrator endpoints on subsequent requests

#### Scenario: Invalid role value

- **WHEN** an administrator submits a role other than `admin` or `user`
- **THEN** the system responds with HTTP 400 and leaves the account unchanged

#### Scenario: Account does not exist

- **WHEN** an administrator targets an account identifier that does not exist
- **THEN** the system responds with HTTP 404 and a JSON error message

### Requirement: Activation administration

The system SHALL allow administrators to activate or deactivate another
account. Deactivation MUST revoke all of that account's tokens immediately and
MUST prevent new logins until reactivation.

#### Scenario: Deactivate an account

- **WHEN** an administrator sets another account's `active` flag to false
- **THEN** the system responds with HTTP 200 and the updated account data
- **THEN** every token belonging to that account is revoked

#### Scenario: Reactivate an account

- **WHEN** an administrator sets a deactivated account's `active` flag to true
- **THEN** the account can log in again and obtain a new token
- **THEN** previously revoked tokens remain invalid

#### Scenario: Deactivated account attempts login

- **WHEN** a deactivated account submits valid credentials
- **THEN** the system responds with HTTP 403 and issues no token

### Requirement: Administrator self-protection

The system SHALL prevent an administrator from changing their own role or
deactivating their own account.

#### Scenario: Administrator changes own role

- **WHEN** an authenticated administrator targets their own account identifier in a role change
- **THEN** the system responds with HTTP 400 and leaves the role unchanged

#### Scenario: Administrator deactivates own account

- **WHEN** an authenticated administrator targets their own account identifier in a status change with `active` set to false
- **THEN** the system responds with HTTP 400 and keeps the account active

### Requirement: Bootstrap administrator

On first startup the system SHALL create an initial administrator from
configuration so that the installation is usable before any public registration
has occurred.

#### Scenario: Empty installation

- **WHEN** the configured administrator username does not exist at startup
- **THEN** the system creates an active account with the `admin` role

#### Scenario: Administrator already exists

- **WHEN** the configured administrator username already exists at startup
- **THEN** the system does not create a duplicate account and does not modify its existing role
