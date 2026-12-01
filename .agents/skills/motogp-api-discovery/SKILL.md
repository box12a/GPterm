---
name: motogp-api-discovery
description: >-
  Structured runbook for exploring, verifying, documenting, and modeling
  endpoints of the undocumented MotoGP Pulselive API
  (https://api.motogp.pulselive.com/motogp/v1). Use whenever adding a new API
  endpoint, investigating live schema changes, discovering undocumented
  Results/Broadcast/Timing Gateway routes, or recording JSON test fixtures.
---

# MotoGP Pulselive API Discovery & Integration

Use this workflow whenever interacting with or implementing endpoints from `https://api.motogp.pulselive.com/motogp/v1`.

## 1. Check Existing Knowledge First

Read [`.agents/context/api-reference.md`](../../context/api-reference.md) to verify whether the endpoint is already documented, verified, or implemented, and review known quirks.

## 2. Polite Live Verification

When probing an endpoint for the first time or discovering undocumented routes:
1. Send minimal, single `GET` requests with a clean `User-Agent` (never loop/hammer the API).
2. Inspect HTTP status codes, response headers (`ETag`, `Cache-Control`, `Content-Type`), and exact query parameter names (watch for `seasonUuid` vs `season_uuid`, `categoryUuid`, `eventUuid`, `test=true`, etc.).
3. Look specifically for **official visual resources** embedded in responses:
   - Team/rider/constructor hex colors (`color`, `text_color`, etc.)
   - Country ISO codes and official flag URLs
   - Circuit layout image URLs, rider portraits, bike/team imagery
   - Official timing PDF / analysis links

## 3. Capture a Deterministic JSON Fixture

1. Save a representative response JSON under `crates/gpterm-api/tests/fixtures/<family>_<name>.json` (e.g., `results_standings_bmwaward_2025.json`).
2. Keep fixtures reasonably compact while preserving all structural variations, nullables, and edge cases (e.g., DNF riders, missing colors, empty sectors).

## 4. Model Defensively in `gpterm-api`

1. Follow RFC 430 naming (`BmwAwardStanding`, `SeasonUuid`, `HttpClient` — not `BMWAward` or `SeasonUUID`).
2. Annotate optional/volatile fields with `#[serde(default)]` and `Option<T>`.
3. Never use `.unwrap()` or `.expect()` in production parsing code; return typed `ApiError` variants (`thiserror`).
4. Map raw DTOs into clean domain structs inside `gpterm-core` (never expose raw Pulselive DTOs to `gpterm-tui` or `gpterm` CLI).

## 5. Write Tests & Update Documentation

1. Add unit tests verifying deserialization against the captured fixture, plus edge-case tests with missing/null fields.
2. Add a `wiremock` test verifying the exact request path, query parameters, status handling (200, 404, 429, 500), and error mapping.
3. Optional live smoke tests hitting the real API **must** be annotated with `#[ignore = "live MotoGP API test"]`.
4. Update [`.agents/context/api-reference.md`](../../context/api-reference.md):
   - Change the endpoint status (`verified` -> `implemented`, or add a new row with `discovered` -> `implemented`).
   - Log any discovered schema quirks in Section 4 (`Discovery Log`).
