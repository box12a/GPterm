# MotoGP Pulselive API — Living Reference & Discovery Registry

> **Base URL**: `https://api.motogp.pulselive.com/motogp/v1`
> **Access**: Public, read-only (`GET` requests returning JSON, no authentication required).
> **Origin**: Undocumented internal API used by official MotoGP web/mobile apps; initial baseline informed by community documentation (`robschmitt/MotoGP-API` and related projects) and expanded through verified discovery.

---

## 1. Status Legend

| Status | Meaning |
| :--- | :--- |
| `documented` | Known from community sources or prompt; exact live schema/params still need verification |
| `verified` | Live HTTP response inspected and JSON fixture captured under `crates/gpterm-api/tests/fixtures/` |
| `implemented` | Modeled in `gpterm-api` with `wiremock` unit tests and domain mapping in `gpterm-core` |
| `discovered` | Newly discovered undocumented endpoint verified by a GPterm agent |

---

## 2. API Politeness & Safety Guidelines

1. **Respect Pulselive infrastructure**: Never hammer endpoints in tight loops.
   - Live timing polling: default `>= 2s`–`3s` interval (configurable, never `< 1s`).
   - Historical seasons/results: cache aggressively on disk (completed seasons rarely change).
2. **Use a clean, honest `User-Agent`**: e.g., `GPterm/<version> (+https://github.com/...)`.
3. **Never commit un-sanitized secrets** (none are expected since the API is public, still inspect payloads before saving fixtures).
4. **Defensive parsing**: Assume any field may become `null`, change type, or vanish between seasons.

---

## 3. Endpoint Catalog

### A. Timing Gateway (Live Timing)

| Endpoint | Query Params | Purpose | Status |
| :--- | :--- | :--- | :--- |
| `GET /timing-gateway/livetiming-lite` | *(none)* | Active session live timing feed (header: category, circuit, event, session, status; rider map: order, pos, number, name, surname, best lap, last lap, laps, team, bike, gap_first, gap_prev, on_pit, status) | `documented` |

> **Discovery Opportunity**: Probe whether additional `/timing-gateway/*` paths (e.g., full timing, sectors, weather, track status, rider lap histories) are exposed during live sessions.

---

### B. Results API (`/results/...`)

| Endpoint | Query Params | Purpose | Status |
| :--- | :--- | :--- | :--- |
| `GET /results/seasons` | *(none)* | List all available championship seasons (`id` UUID, `year`, `current`) | `documented` |
| `GET /results/categories` | `seasonUuid={seasonUuid}` | List championship categories for a season (MotoGP, Moto2, Moto3, MotoE, etc.) | `documented` |
| `GET /results/events` | `seasonUuid={seasonUuid}`, `isFinished={bool}` *(optional)* | List Grand Prix & test events for a season (circuit, country, dates, flags, status) | `documented` |
| `GET /results/sessions` | `eventUuid={eventUuid}`, `categoryUuid={categoryUuid}` | List all sessions (FP1, PR, Q1, Q2, SPR, WUP, RAC, TEST, etc.) for an event/category | `documented` |
| `GET /results/session/{sessionUuid}/classification` | `test={bool}` *(optional)* | Full session classification (positions, riders, teams, constructors, times, gaps, top speed, points, PDF links) | `documented` |
| `GET /results/standings` | `seasonUuid={seasonUuid}`, `categoryUuid={categoryUuid}` | World championship standings (riders, constructors, teams depending on sub-path or fields) | `documented` |
| `GET /results/standings/bmwaward` | `seasonUuid={seasonUuid}` | **BMW M Award** Rider Qualifying Standings | `documented` |

> **Discovery Opportunity**: Verify exact query param casing (`seasonUuid` vs `season_uuid`), constructor/team/independent/rookie standings sub-paths, lap-by-lap analysis endpoints, and official timing PDF URLs when implementing `gpterm-api` (use the `motogp-api-discovery` skill).

---

### C. Broadcast API (`/broadcast/...` & Related Metadata)

| Endpoint | Query Params | Purpose | Status |
| :--- | :--- | :--- | :--- |
| `GET /events` | `seasonYear={year}` *(to verify)* | Broadcast-enriched event calendar, circuit maps, official imagery, weekend schedule | `documented` |
| `GET /riders` | `categoryUuid={id}`, `seasonYear={year}` *(to verify)* | Rider roster, biographical metadata, team/manufacturer colors, portraits | `documented` |
| `GET /teams` | `categoryUuid={id}`, `seasonYear={year}` *(to verify)* | Official teams, primary/secondary hex color codes, bike assets | `documented` |
| `GET /circuits` | *(to verify)* | Circuit profiles, country flags, track layouts, dimensions, records | `documented` |
| `GET /broadcast` *(paths to verify)* | `country={iso}` *(to verify)* | Broadcaster listings and regional TV rights metadata | `documented` |

---

### D. Official Visual Assets & Color Fields

Assets and colors returned inside API JSON responses should be cataloged here as they are verified:
- **Colors**: Team / constructor / rider hex codes (`color`, `text_color`, `background_color` — verify exact field names per endpoint).
- **Flags**: Country ISO codes and official flag image URLs (for circuit countries and rider nationalities).
- **Media**: Circuit layout SVG/PNG URLs, rider headshots/action photos, bike/team imagery.

---

## 4. Discovery Log (Append Verified Quirks Here)

*No live endpoints have been probed yet (Stage 1 governance bootstrap). During Stage 2+, every agent verifying or discovering an endpoint must update the tables above and record any quirks below.*
