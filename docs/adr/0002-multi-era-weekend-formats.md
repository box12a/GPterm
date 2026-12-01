# ADR-0002: Multi-Era Grand Prix Weekend Format Abstraction

- **Status**: Accepted
- **Date**: 2026-12-01
- **Decision Makers**: Project Owner & Architecture Team

## Context

MotoGP weekend structures evolve significantly across eras and championship categories:
- **Pre-2013**: Single combined qualifying session (`QP`), Free Practices, WarmUp, Race.
- **2013–2022**: `FP1–FP3` (combined top 10 advance to `Q2`), `FP4`, `Q1` (top 2 advance to `Q2`), `Q2`, `WUP`, `RAC`.
- **2023–2026 (Sprint Era v1)**: Friday `FP1` + `PR` (top 10 to `Q2`); Saturday `FP2`, `Q1` (top 2 to `Q2`), `Q2` setting a **unified starting grid** for both Tissot Sprint and Grand Prix, `SPR`; Sunday `WUP` + `RAC`.
- **2027+ (Sprint Era v2 / 850cc Regulations)**:
  - **Friday**: `FP1` (45 min), `FP2` (30 min, non-qualifying), and a new **Sprint Qualifying** (15 min, all riders) setting **only Saturday's Sprint grid**.
  - **Saturday**: `FP3` (20 min), **GP Qualifying** (`Q1` with all riders -> top 12 advance to `Q2`) setting **only Sunday's Grand Prix grid**, and the **Tissot Sprint**.
  - **Sunday**: MotoGP `WarmUp` is **removed** (replaced by 10-minute Pit Lane Sighting Laps) prior to the Grand Prix.
- **Other Categories & Tests**: Moto2/Moto3 have no Sprint; MotoE runs two races (`RAC1`/`RAC2`); Pre/Post-season tests use multi-day `TEST` sessions.

Hardcoding a fixed enum of session codes or assuming a single qualifying-to-grid mapping or mandatory WarmUp would break historical browsing and require invasive rewrites whenever MotoGP modifies weekend rules.

## Decision

Adopt a **two-layer, data-driven session and format abstraction**:

1. **Open `SessionKind` in `gpterm-api`**:
   - Parse raw API session types (`type`, `number`, `description`) into a well-typed `SessionKind` enum covering all known session kinds (`FreePractice`, `Practice`, `Qualifying`, `SprintQualifying`, `Sprint`, `WarmUp`, `Race`, `SightingLap`, `Test`) plus an explicit fallback variant `SessionKind::Other(String)`.
   - Always retain the raw API code and localized/raw description on the session model so unknown or future codes (including exact 2027 Sprint Qualifying shortnames once Pulselive publishes them) deserialize cleanly without errors.

2. **Dynamic `WeekendFormat` metadata in `gpterm-core`**:
   - Never drive UI tabs or session lists from a hardcoded template; always render the exact chronological list of sessions returned by the API.
   - Derive an optional `WeekendFormat` descriptor (`LegacyQualifying`, `ClassicQ1Q2`, `SprintUnifiedGrid`, `SprintSplitGrid`, `MultiRace`, `Test`, `Dynamic`) from the observed session list, season year, and category to enrich views with accurate motorsport context:
     - **Qualifying cutoff indicators** (e.g., top 10 in `PR` / top 2 in `Q1` for 2023–2026 vs. top 12 in all-rider `Q1` for 2027+).
     - **Grid linkage (`GridTarget`)** distinguishing unified grids (`2023–2026`) from split Sprint vs. Grand Prix grids (`2027+`).
     - **Optional WarmUp / Sighting Laps** without assuming either exists on every weekend.

## Consequences

### Positive
- Historical seasons (1949–2022), current seasons (2023–2026), 2027+ weekends, support categories, and tests all work seamlessly with zero schema crashes.
- When Pulselive introduces new 2027 session shortnames, GPterm continues to work out of the box via `SessionKind::Other(String)` and only requires a single mapping addition to unlock dedicated badges/cutoff lines.

### Trade-offs
- Matching `SessionKind` requires handling the `Other(String)` fallback cleanly across `gpterm-core` and `gpterm-tui`.
