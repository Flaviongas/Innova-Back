# API Routes

Current HTTP surface for Innova-Back. Keep this file in sync whenever
`InnovaBackApp::router` in `src/main.rs` changes.

Base URL in development: `http://127.0.0.1:8000`

## Authentication

Protected routes require an opaque bearer token:

```http
Authorization: Bearer <token>
```

Tokens are returned by registration and login. Only a BLAKE3 hash is stored in
the database. Logout revokes the token used in that request; deactivating an
account revokes all of its tokens.

## Roles

| Role | Access |
|------|--------|
| `user` | Own account and public routes |
| `admin` | Everything a user can access, plus `/api/admin/*` |

Public registration always creates `user` accounts. Only an administrator can
change roles.

## Route summary

| Method | Route | Access | Purpose |
|--------|-------|--------|---------|
| GET | `/` | Public | Service information |
| GET | `/api/health` | Public | Health check |
| POST | `/api/auth/register` | Public | Create account and issue token |
| POST | `/api/auth/login` | Public | Authenticate and issue token |
| POST | `/api/auth/logout` | Bearer | Revoke current token |
| GET | `/api/me` | Bearer | Current account |
| GET | `/api/admin/users` | Admin | List accounts |
| GET | `/api/admin/stats` | Admin | Account counters |
| GET | `/api/admin/dashboard?months=..&sector=..` | Admin | Aggregate indicators |
| PATCH | `/api/admin/users/{id}/role` | Admin | Change an account role |
| PATCH | `/api/admin/users/{id}/status` | Admin | Activate or deactivate an account |
| POST | `/api/admin/emergencies` | Admin | Create an emergency record |
| GET | `/api/admin/emergencies` | Admin | List emergency records |
| PATCH | `/api/admin/emergencies/{id}` | Admin | Edit emergency fields |
| PATCH | `/api/admin/emergencies/{id}/state` | Admin | Move emergency state |
| POST | `/api/admin/emergencies/{id}/deliveries` | Admin | Record delivered goods |
| POST | `/api/admin/emergencies/{id}/money-deliveries` | Admin | Record cash aid |
| POST | `/api/admin/stock/items` | Admin | Create a stock item |
| GET | `/api/admin/stock/items` | Admin | List stock items |
| PATCH | `/api/admin/stock/items/{id}` | Admin | Edit or retire a stock item |
| POST | `/api/admin/stock/movements` | Admin | Record a stock movement |
| GET | `/api/geo/macrosectores` | Public | Raw macrosectores GeoJSON |
| GET | `/api/macrosectores` | Public | List macrosectores |
| GET | `/api/macrosectores/locate?lat=..&lng=..` | Public | Locate macrosector by GPS |
| GET | `/api/emergencies/lookup?code=...` | Public | Look up an emergency by code |

`{id}` is the account identifier returned in the `user.id` field.

## Shared response shapes

### User

```json
{
  "id": 2,
  "username": "jperez",
  "display_name": "Juan Pérez",
  "role": "user",
  "is_admin": false,
  "active": true
}
```

### Authentication response

```json
{
  "token": "<opaque-token>",
  "token_type": "Bearer",
  "user": {
    "id": 2,
    "username": "jperez",
    "display_name": "Juan Pérez",
    "role": "user",
    "is_admin": false,
    "active": true
  }
}
```

### Error

```json
{ "error": "Descripción del error." }
```

Errors are always JSON. Common statuses: `400` invalid body or value, `401`
missing/invalid token, `403` insufficient role or deactivated account, `404`
unknown route or account, `405` method not allowed, `409` duplicate username,
`500` internal error.

## Endpoints

### `GET /`

Public service metadata.

```json
{
  "service": "innova-back",
  "version": "0.1.0",
  "authentication": "Authorization: Bearer <token>"
}
```

### `GET /api/health`

```json
{ "status": "ok" }
```

### `POST /api/auth/register`

Creates an active account with role `user` and returns a token.

Request:

```json
{
  "username": "jperez",
  "display_name": "Juan Pérez",
  "password": "clave-segura-123"
}
```

Rules: username 3–50 characters (`A-Z`, `a-z`, `0-9`, `.`, `_`, `-`); display
name 2–100 characters; password 8–128 characters.

Responses: `201` authentication response, `400` invalid data, `409` username in
use. The account is created transactionally together with its profile.

### `POST /api/auth/login`

Request:

```json
{ "username": "jperez", "password": "clave-segura-123" }
```

Responses: `200` authentication response, `401` wrong credentials, `403`
deactivated account.

### `POST /api/auth/logout`

Requires a bearer token. Revokes only that token.

Responses: `204` no content, `401` invalid token.

### `GET /api/me`

Requires a bearer token.

Responses: `200` user, `401` invalid token or deactivated account.

### `GET /api/admin/users`

Administrator only.

```json
{ "users": [ { "id": 1, "username": "admin", "...": "..." } ] }
```

Responses: `200` list, `401` anonymous, `403` non-admin.

### `GET /api/admin/stats`

Administrator only.

```json
{ "total": 2, "admins": 1, "active": 2, "disabled": 0 }
```

Responses: `200` counters, `401` anonymous, `403` non-admin.

### `PATCH /api/admin/users/{id}/role`

Administrator only. Request:

```json
{ "role": "admin" }
```

`role` must be `admin` or `user`. Returns the updated user.

Responses: `200` updated user, `400` invalid role or self-change, `401`
anonymous, `403` non-admin, `404` unknown account. An administrator cannot
change their own role.

### `PATCH /api/admin/users/{id}/status`

Administrator only. Request:

```json
{ "active": false }
```

Returns the updated user. Deactivation revokes every token for that account and
blocks new logins until reactivation. Reactivation requires a fresh login; old
tokens remain invalid.

Responses: `200` updated user, `400` self-deactivation, `401` anonymous, `403`
non-admin, `404` unknown account.

## Emergencies

Event-level records for municipal emergencies. One record covers one event and
one help type; a multi-need event is represented as multiple records with
distinct codes. No personal data is stored. Public lookup needs no login.

### Emergency record

```json
{
  "id": 1,
  "code": "TMO-X7K2-Q9P4",
  "category": "incendio",
  "help_type": "alimentos",
  "title": "Incendio calle Prat",
  "address": "Prat 123, Temuco",
  "latitude": -38.7359,
  "longitude": -72.5904,
  "macrosector": "centro",
  "delivered": [{ "item": "Colchoneta 1 plaza", "quantity": 4 }],
  "state": "en_proceso",
  "created_by": 1,
  "created_at": "2026-11-22T17:00:00",
  "updated_at": "2026-11-22T17:05:00"
}
```

`macrosector` is auto-assigned on create from the coordinates (or `null`
outside all sectors) and re-derived when coordinates change.

Categories: `incendio`, `terremoto`, `inundacion`, `temporal`, `otro`. Help
types: `alimentos`, `higiene`, `abrigo`, `dinero`, `materiales`, `otro`.
States: `recibida`, `en_proceso`, `entregada`.

Titles are 3–120 characters and must not contain RUTs or phone numbers.
Lookup codes are normalized (uppercase, spaces and hyphens ignored), so
`tmo x7k2 q9p4` resolves the same record.

### `POST /api/admin/emergencies`

Administrator only. Request:

```json
{
  "category": "incendio",
  "help_type": "alimentos",
  "title": "Incendio calle Prat",
  "address": "Prat 123, Temuco",
  "latitude": -38.7359,
  "longitude": -72.5904,
  "state": "recibida"
}
```

`state` is optional and defaults to `recibida`; it may also be created
directly as `en_proceso` or `entregada` for aid delivered urgently before
registration. `address` (3–200 chars) and coordinates (latitude −90..90,
longitude −180..180) are required. The response is the emergency record with
its generated code.

Responses: `201` record, `400` invalid category, help type, title, address,
coordinates or state, `401` anonymous, `403` non-admin.

### `GET /api/admin/emergencies`

Administrator only. Returns `{ "emergencies": [...] }` with all records, most
recent first.

Responses: `200` list, `401` anonymous, `403` non-admin.

### `PATCH /api/admin/emergencies/{id}`

Administrator only. Any admin may edit any record. Request fields are all
optional:

```json
{ "title": "Incendio calle Prat 123", "help_type": "abrigo" }
```

Responses: `200` updated record, `400` invalid value, `401` anonymous, `403`
non-admin, `404` unknown record.

### `PATCH /api/admin/emergencies/{id}/state`

Administrator only. Request:

```json
{ "state": "entregada" }
```

Any transition between `recibida`, `en_proceso` and `entregada` is allowed.

Responses: `200` updated record, `400` invalid state, `401` anonymous, `403`
non-admin, `404` unknown record.

### `GET /api/emergencies/lookup?code=...`

Public, no login required. Returns the event view without `id` or
`created_by`:

```json
{
  "code": "TMO-X7K2-Q9P4",
  "category": "incendio",
  "help_type": "alimentos",
  "title": "Incendio calle Prat",
  "address": "Prat 123, Temuco",
  "latitude": -38.7359,
  "longitude": -72.5904,
  "macrosector": "centro",
  "delivered": [{ "item": "Colchoneta 1 plaza", "quantity": 4 }],
  "state": "en_proceso",
  "created_at": "2026-11-22T17:00:00",
  "updated_at": "2026-11-22T17:05:00"
}
```

`macrosector` is the derived sector id (e.g. `centro`) or `null` when the
point falls outside all sectors; it is assigned on creation and re-derived
only when the coordinates change. Pre-existing rows read as `null`.

Responses: `200` event view, `404` unknown or malformed code, `405` wrong
method.

## Stock

Event-level records carry one record per event and one help type; a
multi-need event is represented as multiple records with distinct codes.
The stock ledger tracks physical goods: items, movements and delivered lines.

### Stock item

```json
{
  "id": 1,
  "name": "Colchoneta 1 plaza",
  "unit": "unidad",
  "category": "abrigo",
  "quantity": 66,
  "threshold": 10,
  "low_stock": false,
  "active": true,
  "created_at": "2026-11-22T17:00:00",
  "updated_at": "2026-11-22T17:05:00"
}
```

Categories: `alimentos`, `higiene`, `abrigo`, `materiales`, `otro` (never
`dinero`). `low_stock` is true exactly when `quantity <= threshold`. Items
are retired, not deleted: a retired item rejects new writes but keeps its
history.

### `POST /api/admin/stock/items`

Administrator only. Request:

```json
{
  "name": "Colchoneta 1 plaza",
  "unit": "unidad",
  "category": "abrigo",
  "quantity": 50,
  "threshold": 10
}
```

Names are unique; quantity and threshold must be non-negative. An opening
quantity greater than zero is auto-logged as the first `compra` movement.

Responses: `201` item, `400` invalid value, `401` anonymous, `403`
non-admin, `409` duplicate name.

### `GET /api/admin/stock/items`

Administrator only. Returns `{ "items": [...] }`. With `?low_only=true`,
returns only flagged items.

Responses: `200` list, `401` anonymous, `403` non-admin.

### `PATCH /api/admin/stock/items/{id}`

Administrator only. Any subset of `name`, `unit`, `category`, `threshold`,
`active` may be sent. Quantity changes only through movements, never by
editing the item.

Responses: `200` updated item, `400` invalid value, `401` anonymous, `403`
non-admin, `404` unknown item, `409` duplicate name.

### `POST /api/admin/stock/movements`

Administrator only. Request:

```json
{
  "item_id": 1,
  "delta": -4,
  "reason": "entrega",
  "note": "Entrega TMO-X7K2-Q9P4",
  "emergency_code": "TMO-X7K2-Q9P4"
}
```

`reason` is one of `compra`, `entrega`, `ajuste`, `regularizacion`; `delta`
must be non-zero; outbound movements must not drive the quantity below zero.
`note` and `emergency_code` are optional; a given code must resolve to an
existing emergency. Retired items reject new movements.

Responses: `201` movement, `400` invalid or short-stock movement, `401`
anonymous, `403` non-admin, `404` unknown item or code.

### `POST /api/admin/emergencies/{id}/deliveries`

Administrator only. Records handed-over goods and decrements stock
atomically. The emergency state is never touched. Request:

```json
{ "lines": [{ "item_id": 1, "quantity": 4 }] }
```

Every line must name an active item with a positive quantity, and the whole
write fails with 400 if any line exceeds stock — nothing moves. Each line
creates one `entrega` movement linked to the emergency code and is appended
to the emergency's delivered lines.

Responses: `200` updated emergency including `delivered`, `400` invalid
lines or short stock with nothing recorded, `401` anonymous, `403`
non-admin, `404` unknown emergency.

### `POST /api/admin/emergencies/{id}/money-deliveries`

Administrator only. Records cash aid against an existing emergency. The
emergency state and stock are never touched. Request:

```json
{ "amount_clp": 180000, "note": "Transferencia BancoEstado" }
```

`amount_clp` must be a positive integer number of Chilean pesos; `note` is
optional. The write appends one `entrega` row to the cash ledger. Cash may
be recorded on any help type, so a single emergency can receive both goods
and money.

Responses: `201` cash movement, `400` invalid amount, `401` anonymous,
`403` non-admin, `404` unknown emergency.

### `GET /api/admin/dashboard?months=..&sector=..`

Administrator only. Returns one aggregate payload for the indicators screen.
`months` is 1–12 and defaults to 12; the window covers the last N calendar
months including the current month in `America/Santiago`. `sector` is
optional: omit it for the whole city, or pass a sector id. `costanera` is
accepted as an alias for `costanera-del-cautin`.

Requests are counted by `created_at`; deliveries are counted by their ledger
timestamp. The same window applies to both. `by_sector` is always citywide,
even when `sector` is set; every other section is scoped to the selected
sector. Months and heatmap cells are dense, so empty buckets are returned as
zero.

```json
{
  "meta": {
    "generated_at": "2026-11-26T14:03:00Z",
    "timezone": "America/Santiago",
    "months": 12,
    "period": { "from": "2025-12-01", "to": "2026-11-26" },
    "sector": null,
    "sector_label": "Ciudad",
    "ranking_scope": "city"
  },
  "totals": {
    "requests": 27,
    "delivered": 7,
    "product_units": 120,
    "product_deliveries": 17,
    "money_deliveries": 3,
    "delivered_units": 123,
    "amount_clp": 550000
  },
  "by_need": [{ "help_type": "abrigo", "count": 7 }],
  "by_category": [{ "category": "incendio", "count": 7 }],
  "by_delivery_need": [
    { "help_type": "abrigo", "product_units": 20, "product_deliveries": 5, "money_deliveries": 0, "delivered_units": 20, "amount_clp": 0 }
  ],
  "by_sector": [
    { "macrosector": "pedro-de-valdivia", "name": "PEDRO DE VALDIVIA", "count": 8, "product_units": 44, "product_deliveries": 5, "money_deliveries": 1, "delivered_units": 45, "amount_clp": 250000 },
    { "macrosector": null, "name": "Sin sector", "count": 1, "product_units": 0, "product_deliveries": 0, "money_deliveries": 0, "delivered_units": 0, "amount_clp": 0 }
  ],
  "status": [
    { "state": "recibida", "count": 8 },
    { "state": "en_proceso", "count": 12 },
    { "state": "entregada", "count": 7 }
  ],
  "monthly": [{ "month": "2026-11", "requests": 27 }],
  "daily": [{ "date": "2026-11-26", "count": 3 }],
  "heatmap": {
    "hours": [0, 1, 2],
    "rows": [{ "weekday": 0, "cells": [{ "hour": 0, "count": 0 }] }]
  },
  "coverage": { "located": 26, "unlocated": 1 }
}
```

`amount_clp` is cash delivered only; product valuation is out of scope.
Delivered units are product quantities plus one per cash delivery. Only
`entrega` movements linked to an emergency are counted. `daily` is sparse —
only days with requests — sorted ascending by local `America/Santiago` date;
missing dates are zero. The calendar consumes `daily` while the heatmap stays
as the DOCX fallback. The heatmap covers all 24 hours, Monday-first. Zero-count help types are omitted from `by_need`
and `by_delivery_need`; sector, month and heatmap buckets remain dense.

Responses: `200` dashboard payload, `400` invalid `months` or sector, `401`
anonymous, `403` non-admin.

## Macrosectores

Public reference data from IDE Temuco (open data, attribution required:
IDE Temuco / Municipalidad de Temuco). No login needed for any of these.

### `GET /api/geo/macrosectores`

Returns the vendored `public/data/macrosectores.geojson` file byte-for-byte:
a GeoJSON FeatureCollection of the 10 official Temuco polygons in WGS84,
`Content-Type: application/geo+json`.

### `GET /api/macrosectores`

Returns `{ "macrosectores": [...] }` with one entry per sector:

```json
{ "id": "centro", "name": "CENTRO", "area_km2": 5.0, "num_uveci": 3, "pob_total": 10000 }
```

`id` is a stable slug of the official name. Esri bookkeeping fields are not
exposed.

Responses: `200` list of 10 sectors.

### `GET /api/macrosectores/locate?lat=..&lng=..`

Returns `{ "macrosector": {...} | null }` for the sector containing the
point, using even-odd ray casting (holes respected). Points outside all 10
polygons — rural gaps, the ocean, far away — return an explicit null with
HTTP 200. Out-of-range or non-numeric coordinates return 400.

Responses: `200` sector or null, `400` invalid coordinates, `405` wrong
method.

## Route maintenance

- Add or change routes in `src/main.rs`.
- Update the summary table and the endpoint section in this file in the same
  change.
- One record covers one event and one help type; a multi-need event is
  represented as multiple records with distinct codes.
- Macrosector data: `public/data/macrosectores.geojson` (IDE Temuco, open
  data, attribution required — see `public/data/README.md`). Attribution:
  IDE Temuco / Municipalidad de Temuco.
- Update `README.md` if the public quick-start flow changes.
