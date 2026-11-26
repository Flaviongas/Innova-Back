# Reporting Specification

## Purpose

Provides administrators with one aggregate view of request and delivery activity over a selected month window and territory, so the operational indicators dashboard can be fed without loading raw records.

## Requirements

### Requirement: Admin-only dashboard access

The system SHALL expose the dashboard aggregate only to authenticated administrators. Anonymous requests MUST receive HTTP 401 and non-admin accounts MUST receive HTTP 403; neither may receive dashboard data.

#### Scenario: Administrator reads dashboard

- **WHEN** an administrator requests the dashboard with a valid bearer token
- **THEN** the system responds with HTTP 200 and the aggregate payload

#### Scenario: Regular user is refused

- **WHEN** a non-admin account requests the dashboard
- **THEN** the system responds with HTTP 403 and no aggregate data

#### Scenario: Anonymous request is refused

- **WHEN** a client without a valid bearer token requests the dashboard
- **THEN** the system responds with HTTP 401 and no aggregate data

### Requirement: Month window and timezone

The dashboard SHALL accept a `months` window from 1 to 12, defaulting to 12. The window MUST cover the last N calendar months including the current month in `America/Santiago`. Invalid values MUST be rejected with HTTP 400.

#### Scenario: Default window

- **WHEN** an administrator requests the dashboard without `months`
- **THEN** the system uses the last 12 calendar months including the current month

#### Scenario: Valid shorter window

- **WHEN** an administrator requests `months=3`
- **THEN** the system reports only the current month and the two preceding calendar months

#### Scenario: Invalid window

- **WHEN** an administrator requests `months=0`, `months=13` or a non-numeric value
- **THEN** the system responds with HTTP 400 and no aggregate data

### Requirement: Territory filter and alias

The dashboard SHALL accept an optional `sector` filter. When omitted or empty, the scope is citywide. The system MUST accept `costanera` as an alias for the stored `costanera-del-cautin` sector id. Unknown sector values MUST be rejected with HTTP 400.

#### Scenario: Citywide scope

- **WHEN** an administrator requests the dashboard without `sector`
- **THEN** the scoped request and delivery sections cover all sectors

#### Scenario: Sector scope

- **WHEN** an administrator requests `sector=centro`
- **THEN** the scoped request and delivery sections cover only CENTRO

#### Scenario: Alias accepted

- **WHEN** an administrator requests `sector=costanera`
- **THEN** the system applies the filter as `costanera-del-cautin`

#### Scenario: Unknown sector

- **WHEN** an administrator requests an unregistered sector id
- **THEN** the system responds with HTTP 400 and no aggregate data

### Requirement: Request metrics

The dashboard SHALL report requests created inside the window and matching the territory filter: total requests, current-state counts, counts by help type, counts by event category, monthly buckets and a weekday × hour heatmap. State counts MUST reflect the current state, not historical transitions.

#### Scenario: Request totals and needs

- **WHEN** an administrator requests a window containing 27 requests
- **THEN** the total is 27 and the per-help-type counts sum to 27

#### Scenario: Current-state distribution

- **WHEN** requests in the window are currently 8 `recibida`, 12 `en_proceso` and 7 `entregada`
- **THEN** the state section reports those three counts and they sum to the request total

#### Scenario: Monthly buckets

- **WHEN** an administrator requests a 12-month window
- **THEN** the response contains 12 monthly buckets in chronological order, including months with zero requests

#### Scenario: Weekday and hour heatmap

- **WHEN** requests were created at local times in `America/Santiago`
- **THEN** each request contributes to exactly one weekday × hour cell in the scoped heatmap

#### Scenario: Coverage counters

- **WHEN** the scoped window contains requests with and without a macrosector
- **THEN** the coverage section reports the located and unlocated counts and they sum to the request total

### Requirement: Delivery metrics

The dashboard SHALL report deliveries that occurred inside the window and match the territory filter, grouped by the linked emergency's help type. Product quantities and cash deliveries MUST be reported separately, and only `entrega` movements linked to an emergency SHALL count.

#### Scenario: Product deliveries

- **WHEN** stock deliveries occurred in the window
- **THEN** the response reports product units and delivery counts by help type

#### Scenario: Cash deliveries

- **WHEN** cash deliveries occurred in the window
- **THEN** the response reports the cash delivery count and total CLP by help type

#### Scenario: Mixed aid

- **WHEN** an emergency received both products and cash
- **THEN** both contributions appear under that emergency's help type

#### Scenario: Unlinked stock movement

- **WHEN** an `entrega` stock movement has no emergency code
- **THEN** it is excluded from dashboard delivery metrics

### Requirement: Cash-only amount reporting

The dashboard's amount totals MUST represent cash delivered only. Product deliveries MUST contribute zero CLP; valuation of in-kind goods is out of scope.

#### Scenario: Cash total

- **WHEN** the window contains 550,000 CLP in cash deliveries
- **THEN** the amount total is 550,000 CLP

#### Scenario: Product rows

- **WHEN** a help type has product deliveries but no cash
- **THEN** its amount is zero while its product units are reported separately

### Requirement: Unit aggregation

The dashboard SHALL define delivered units as product quantities plus one unit per cash delivery. Product quantities from different items are summed as reported units; the system MUST NOT claim they share a physical unit.

#### Scenario: Product units

- **WHEN** the window contains 19 mattress units and 57 rice sacks
- **THEN** the reported product units are 76

#### Scenario: Cash counted as units

- **WHEN** the window contains three cash deliveries and 120 product units
- **THEN** the reported delivered units are 123

### Requirement: Citywide territorial ranking

The dashboard SHALL always return a citywide territorial ranking for the window, even when a sector filter is applied. The ranking MUST include all 10 official sectors plus a separate `sin_sector` bucket, including sectors with zero activity.

#### Scenario: Sector filter does not shrink ranking

- **WHEN** an administrator requests `sector=centro`
- **THEN** the ranking still contains every sector and citywide counts

#### Scenario: Unlocated bucket

- **WHEN** requests or deliveries have no macrosector
- **THEN** they appear under `sin_sector`, not under a sector

#### Scenario: Zero-activity sectors

- **WHEN** a sector has no requests or deliveries in the window
- **THEN** it still appears in the ranking with zero counts

### Requirement: Dashboard response completeness

The dashboard SHALL return all sections required by the indicators screen in one response, including period metadata, totals, request breakdowns, delivery breakdowns, citywide ranking, state distribution, monthly buckets, heatmap and coverage. Empty periods MUST return zeroed structures rather than HTTP 404.

#### Scenario: Empty period

- **WHEN** the window and filter contain no data
- **THEN** the system responds with HTTP 200 and zeroed totals and buckets

#### Scenario: Single response

- **WHEN** an administrator loads the indicators screen
- **THEN** one dashboard request supplies every section the screen renders
