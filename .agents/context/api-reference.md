# MotoGP Pulselive API — Living Reference & Discovery Registry

> **Base URL**: `https://api.motogp.pulselive.com/motogp/v1`
> **Access**: Public, read-only (`GET` requests returning JSON, no authentication required).
> **Origin**: Undocumented internal API used by official MotoGP web/mobile apps; verified live on 2026-12-01 with recorded fixtures under `crates/gpterm-api/tests/fixtures/`.

---

## 1. Status Legend

| Status | Meaning |
| :--- | :--- |
| `documented` | Known from community sources; exact live schema/params still need verification |
| `verified` | Live HTTP response inspected and JSON fixture captured under `crates/gpterm-api/tests/fixtures/` |
| `implemented` | Modeled in `gpterm-api` with `wiremock` unit tests |
| `discovered` | Newly discovered undocumented endpoint/behavior verified by a GPterm agent |

---

## 2. API Politeness & Caching Headers

- Live responses currently send `Cache-Control: stale-while-revalidate=600, stale-if-error=86400, max-age=30` on Results & Broadcast routes, and `Cache-Control: public, max-age=5, stale-while-revalidate=5` on `/timing-gateway/livetiming-lite`.
- Live timing polling: default `>= 2s`–`3s` interval (respecting the 5s CDN max-age; never `< 1s`).
- Historical seasons/results: cache aggressively on disk in `gpterm-core`.
- Use clean `User-Agent`: `GPterm/<version>`.

---

## 3. Endpoint Catalog

### A. Timing Gateway (Live Timing)

| Endpoint | Query Params | Purpose | Status |
| :--- | :--- | :--- | :--- |
| `GET /timing-gateway/livetiming-lite` | *(none)* | Active/latest session live timing feed (`head`, `rider` map, `event` with `assets` & `circuit.asset` SVG URL) | `implemented` |

---

### B. Results API (`/results/...`)

| Endpoint | Query Params | Purpose | Status |
| :--- | :--- | :--- | :--- |
| `GET /results/seasons` | *(none)* | List all 79+ championship seasons (`id`, `year`, `current`) — includes `2027` (`current: true`) | `implemented` |
| `GET /results/categories` | `seasonUuid={seasonUuid}` | List categories for a season (`id`, `name` e.g. `"MotoGP™"`, `legacy_id`) | `implemented` |
| `GET /results/events` | `seasonUuid={seasonUuid}`, `isFinished={bool}` *(optional)* | List Grands Prix & tests (`id`, `toad_api_uuid`, `test`, `status`, `country`, `circuit`, `event_files`) | `implemented` |
| `GET /results/sessions` | `eventUuid={eventUuid}`, `categoryUuid={categoryUuid}` | List sessions (`id`, `type` e.g. `"FP"`, `"PR"`, `"Q"`, `"SPR"`, `"WUP"`, `"RAC"`, `number`, `status`, `date`, `condition`) | `implemented` |
| `GET /results/session/{sessionUuid}/classification` | `test={bool}` | Full classification + `records` + `file` + `files` (PDF reports: analysis, lap chart, max speed, etc.) | `implemented` |
| `GET /results/event/{eventUuid}/category/{categoryUuid}/grid` | *(none)* | Starting grid (`qualifying_position`, `qualifying_time`, `team_name`, `rider`) | `implemented` |
| `GET /results/standings` | `seasonUuid={seasonUuid}`, `categoryUuid={categoryUuid}` | **[DEPRECATED — HTTP `410 Gone`]** Retired by Pulselive in favor of `GET /motogp/v2/results/world-standings` | `deprecated` |
| `GET /v2/results/world-standings` | `category={catUuid}`, `type={rider\|constructor\|team}`, `season={seasonUuid}` *(opt.)*, `event={eventUuid}` *(opt.)* | **Official FIM World Standings** (native Riders, Constructors, and Teams standings, PDF/XML links, fractional points) | `implemented` |
| `GET /v2/results/classifications` | `session={sessionUuid}`, `seasonYear={year}` *(opt.)*, `test={bool}` *(opt.)* | v2 session classification (flat `team_name`, top-level `constructor`) | `verified` |
| `GET /v2/results/bmw-award` | `season_year={year}` | v2 BMW M Award qualifying standings (takes integer year directly) | `verified` |
| `GET /v2/results/entries` | `eventId={eventUuid}`, `categoryId={catUuid}` | Official per-event entry list (`wildcard`, `replacement`, `rookieOfTheYear`, `independentTeamRider`) | `verified` |
| `GET /results/standings/bmwaward` | `seasonUuid={seasonUuid}` | **BMW M Award** Rider Qualifying Standings (`file`, `classification`) | `implemented` |
| `GET /results/standings/files` | `seasonUuid={seasonUuid}`, `categoryUuid={categoryUuid}` | Official championship PDF report URLs (podiums, pole positions, rookie, independent, team, constructor reports) | `verified` |

> **Verified 400 Responses (Non-Existent Paths on v1)**: `/results/standings/constructors`, `/results/standings/teams`, `/results/standings/constructor`, `/results/standings/team`, `/results/standings/rookie`, `/results/standings/independent`, `/results/session/{id}/analysis`, `/results/session/{id}/laps`, `/results/event/{ev}/category/{cat}/entry` all returned HTTP `400`. Native Constructors and Teams standings are served by `GET /v2/results/world-standings` (see #15 below), with derived rider aggregation retained in `gpterm-core` only as a fallback for historical seasons lacking native rows.

---

### C. Broadcast API (`/categories`, `/events`, `/riders`, `/teams`)

| Endpoint | Query Params | Purpose | Status |
| :--- | :--- | :--- | :--- |
| `GET /categories` | `seasonYear={year}` | Broadcast-API category UUIDs for a season (`id`, `name`, `legacy_id` — matches `/teams` `categoryUuid`) | `verified` |
| `GET /events` | `seasonYear={year}` | Broadcast-enriched calendar (circuit tracks, `assets` FLAG/BACKGROUND/TOP, `event_categories` lap counts, `schedule`, `broadcasts`) | `implemented` |
| `GET /events/{eventUuid}` | *(none)* | Single event detail (using Results `toad_api_uuid`), full weekend `broadcasts` slots & `schedule` | `implemented` |
| `GET /riders` | `seasonYear={year}` | Rider roster with nationality SVG `flag`, `current_career_step` team hex `color`/`text_color`, and `pictures` URLs | `implemented` |
| `GET /riders/{riderUuid}` | *(none)* | Single rider detail (using Results `riders_api_uuid`), full season-by-season `career` history & `legend` flag | `implemented` |
| `GET /riders/{legacyId}/statistics` | *(none)* | Full season-by-season career championship statistics across all classes (`season` string, `category`, `constructor`, `starts`, `points`, `position`, `podiums`, `poles`) | `implemented` |
| `GET /teams` | `categoryUuid={broadcastCategoryUuid}`, `seasonYear={year}` | Official teams with hex `color`, `text_color`, `background_picture`, `picture`, `riders`, and `social_media` | `implemented` |

> **Verified 400 Responses (Non-Existent Paths / Missing Required Params on v1)**: `/circuits`, `/broadcast`, `/broadcasters`, `/seasons`, `/categories` without `seasonYear`, and `/teams` without `categoryUuid` returned HTTP `400`. Circuit and schedule data are embedded inside `/events` and `/events/{id}`.

---

## 4. Discovery Log (Verified Quirks & Cross-API Bridges)

1. **Distinct Category UUIDs Across Results vs. Broadcast `/teams` vs. Broadcast `/events` (2026-12-01, expanded 2026-12-12)**:
   - Results API (`/results/categories`), Broadcast `/teams` (`categoryUuid`), and Broadcast `/events` (`categories[].id`) each use **separate UUID namespaces** — passing a Broadcast `/events` category UUID (e.g., Moto3 `7b0adf61-0a93-4e3d-a7ef-1fee93c2591f`) to `GET /teams` returns `HTTP 404`!
   - Verified Broadcast `/teams` category UUIDs (all confirmed `HTTP 200` live):
     - **MotoGP™** (`legacy_id: 3`): `737ab122-76e1-4081-bedb-334caaa18c70`
     - **Moto2™** (`legacy_id: 2`): `ea854a67-73a4-4a28-ac77-d67b3b2a530a`
     - **Moto3™** (`legacy_id: 1`): `1ab203aa-e292-4842-8bed-971911357af1`
     - **MotoE™** (`legacy_id: 19`): `cf196668-f900-4116-af79-810b91828a37`
     - **500cc** (Results `legacy_id: 3`, Broadcast career `legacy_id: -1`!): `5a2a0bae-2060-475e-867d-3b6a34dbe370`
     - **250cc** (`legacy_id: 5`): `f4c00279-2ae2-42fa-8bce-01c5eaedf392`
     - **125cc** (`legacy_id: 10`): `578be24b-3cd6-498f-9ed8-f0817be88467`
   - **Rule**: Never pass Broadcast `/events` category UUIDs into `GET /teams`; match `"500cc"` by name before `legacy_id: 3`, and deserialize category `legacy_id`/`timing_id` with `deserialize_opt_u32_lossy` to handle `-1` sentinels cleanly.
2. **Cross-API Event & Rider UUID Bridges (2026-12-01)**:
   - Results Event `toad_api_uuid` -> Broadcast `GET /events/{toad_api_uuid}`.
   - Results Rider `riders_api_uuid` (also duplicated as `riders_id`) -> Broadcast `GET /riders/{riders_api_uuid}`.
3. **Inconsistent Hex Color Formatting (2026-12-01)**:
   - Timing Gateway `/timing-gateway/livetiming-lite` emits hex colors **without** a leading `#` (e.g., `"color": "e50000"`, `"text_color": "ffffff"`).
   - Broadcast API `/teams` and `/riders` emit hex colors **with** a leading `#` (e.g., `"color": "#ad0000"`, `"text_color": "#ffffff"`).
   - `LiveTimingRiderDto::normalized_color_hex()` normalizes this consistently.
4. **Upstream Misspelling in Broadcast Circuit Tracks (2026-12-01)**:
   - `/events` circuit `tracks[]` uses `"lenght"` and `"lenght_units"` instead of `"length"` / `"length_units"`. Modeled via `#[serde(rename = "lenght", alias = "length")]`.
5. **Split Session Type + Number in Results API (2026-12-01)**:
   - `/results/sessions` emits `type: "FP", number: 1` (for `FP1`) and `type: "Q", number: 2` (for `Q2`), whereas `/timing-gateway/livetiming-lite` emits combined `session_shortname: "FP2"`. Both map into the open `SessionKind` enum (with `Other(String)` for future/2027+ codes).
6. **Classification Shape Differences: Race vs. Practice/Qualifying (2026-12-01)**:
   - Race/Sprint rows populate `time`, `average_speed`, `points`, and `gap: { first, lap }`.
   - Practice/Qualifying rows populate `best_lap: { number, time }`, `top_speed`, and `gap: { first, prev }` (no `points`).
7. **Official Visual Asset URLs Confirmed (2026-12-01)**:
   - Country flags: `https://photos.motogp.com/countries/flags/iso2/{ISO}.svg` (returned in `riders[].country.flag` and `events[].assets[type=FLAG].path`).
   - Circuit layout SVGs & PNGs: `live_timing.event.circuit.asset` (e.g., `val44-info.svg`) and Broadcast `events[].circuit.tracks[].assets` (`{"info": {...SVG...}, "simple": {...PNG...}}`).
   - Rider profiles/bikes/helmets: `riders[].current_career_step.pictures.*`.
   - Team banners/pictures: `teams[].background_picture` and `teams[].picture`.
8. **PHP/Symfony Empty-Map-as-Array & Explicit `null` Quirk (2026-12-01, hardened 2026-12-12)**:
   - Map fields such as `events[].circuit.tracks[].assets` are emitted as JSON objects (`{"info": ..., "simple": ...}`) when non-empty, but as an empty JSON array (`[]`) when empty; other map fields such as `classification.files` may be explicitly `null`. All map fields in `gpterm-api` use `deserialize_map_or_empty_seq` (implemented via a custom `serde::de::Visitor` to preserve exact field error diagnostics).
   - Non-`Option` DTO blocks and scalar fields (such as `head`, `classification`, `rider`, `options`, booleans, and numeric stat counters across `live_timing.rs`, `results.rs`, and `broadcast.rs`) may also be emitted as explicit `null` during session resets or pre-season windows; all such fields use `#[serde(default, deserialize_with = "deserialize_null_default")]`.
9. **Negative Position Sentinel (`pos: -1`) in Live Timing (2026-12-01)**:
   - `/timing-gateway/livetiming-lite` emits `"pos": -1` (and omits `last_lap`) for unclassified (`status_name: "NC"`) riders who have not yet set a lap time. Parsed via `deserialize_opt_positive_u32` so `pos <= 0` maps cleanly to `None`.
10. **Polymorphic `session_files` Values on Official Tests vs. Grands Prix (2026-12-01)**:
   - On Grand Prix sessions, `session_files` values are objects (`{"url": "...", "menu_position": 1}`), whereas on official test sessions (e.g., 2027 Valencia Test `VC1`), `/results/sessions` emits bare URL strings (`"https://.../Classification.pdf"`) or `null`. `DocumentFileDto` implements a custom `serde::de::Visitor` accepting all three forms.
11. **Test Classification `fastest_lap` & Internal Race Status Codes (2026-12-01)**:
   - On `GET /results/session/{id}/classification?test=true`, the best lap time is emitted under `"fastest_lap": "01:29.834"` (empty string `""` for `NC` riders) instead of `best_lap.time`.
   - Race classifications emit internal status codes (`"INSTND"` = classified, `"OUTSTND"` / `"NOTFINISHFIRST"` = `DNF`) and `average_speed` in **km/h** (mean race speed, whereas practice/qualifying emit `top_speed` trap speed in km/h).

12. **HTTP `424 Failed Dependency` (`"WAF block detected."`) on 2026 Standings (2026-12-02, superseded by #15)**:
    - Prior to the v1 retirement (`410 Gone`, see #15), `GET /results/standings` for season `2026` (`e88b4e43-2209-47aa-8e83-0e0b1cedde6e`) returned HTTP `424` with body `"WAF block detected."`. `gpterm-core` still sets `api_blocked: true` on `424` (distinct from `404`/empty unpublished standings) so the TUI surfaces a clear upstream notice if any standings route is WAF-blocked.
13. **Ongoing GP Weekend Omitted by `isFinished=false` & `"CURRENT"` Status (2026-12-02, `robschmitt/MotoGP-API#6`)**:
    - Calling `GET /results/events?seasonUuid=...&isFinished=false` omits an event that is currently underway, and ongoing Grand Prix weekends may carry `"status": "CURRENT"` rather than `"LIVE"`.
    - **Rule**: Always omit `isFinished` (pass `None`, as `gpterm-core` does) and treat both `"LIVE"` and `"CURRENT"` as active in `select_latest_event`.
14. **Mislabeled `+00:00` Offset on `/results/sessions` `date` Field (2026-12-02, `robschmitt/MotoGP-API#5`)**:
    - `GET /results/sessions` emits `date` formatted with `+00:00` even though the wall-clock time is actually the local circuit time (not UTC).
    - **Rule**: Never compute UTC countdowns or live wake-up windows from `/results/sessions` `date`. Always use Broadcast `GET /events` `broadcasts[].date_start` / `date_end`, which include accurate local timezone offsets (e.g., `+07:00`, `+01:00`).
15. **Hard Deprecation (`410 Gone`) of `/v1/results/standings` & MotoGP API `v2` Cutover (2026-12-11)**:
    - `GET /motogp/v1/results/standings` now returns `HTTP 410 Gone` (`{"error":"deprecated","message":"Use /motogp/v2/results/world-standings"}`) for all seasons.
    - `GET /motogp/v2/results/world-standings?category={uuid}&season={uuid}&type={rider|constructor|team}` provides native official FIM standings for Riders, Constructors, and Teams (plus `independent-rider`, `independent-team`, `best-independent-rider`, and optional `event`/`session` snapshots). Unstarted seasons (e.g. `2027`) return `HTTP 404` (`session_not_found`).
    - Full standalone community OpenAPI 3.1 + Markdown documentation (covering all 4 `v2` endpoints and 30+ `v1`/Sportsdata/Timing endpoints extracted from `motogp.com`'s production bundle) is maintained in the companion repository [box12a/motogp-api-docs](https://github.com/box12a/motogp-api-docs).
