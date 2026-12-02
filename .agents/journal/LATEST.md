# GPterm Agent Journal — Latest Entries

> Rolling window of the **10 most recent agent modifications**. Always read this file at the start of every session. Full monthly archives live in `.agents/journal/YYYY-MM.md`.

## Active Issues & Known Gotchas

- **Constructors/Teams Standings Aggregation**: Direct `/results/standings/constructors` and `/results/standings/teams` return HTTP `400` on Pulselive v1 (`standings/files` returns PDF links); `gpterm-core` provides transparent `is_derived: true` aggregation with official PDF links.
- **Distinct Category UUIDs Across APIs**: Results API, Broadcast `/teams`, and Broadcast `/events` use different category UUIDs — always bridge them via numeric `legacy_id` / `timing_id` (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
- **Host System Skill Directory**: `/skills/system/` is intentionally ignored in `.gitignore` and must not be deleted or modified.

---

## [2026-12#020] Eliminate ghost letters in Details & Visuals via DEC Mode 2026 synchronized clear+redraw on selection and image updates

- **Timestamp (UTC)**: 2026-12-02T17:21:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/tui-details-ghost-letters-sync-clear`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#020`

### Summary
Added DEC Private Mode 2026 (`BeginSynchronizedUpdate`/`EndSynchronizedUpdate`) synchronized clear+redraw in `TerminalGuard::draw_frame` and triggered `needs_clear` whenever row selection changes under `emoji_flags` (or when a background image finishes decoding), eliminating leftover ghost characters in `Details & Visuals` (Starting Grid & Rider Stats) with zero flicker while preserving default emoji flags.

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{terminal.rs,app.rs}`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (53 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#019] Fix stale season categories blocking Calendar category cycling, align Live badge box with Next Event, and render flush-left non-classified headers with real blank spacers

- **Timestamp (UTC)**: 2026-12-02T16:47:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/tui-calendar-category-and-layout-polish`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#019`

### Summary
Fixed Calendar/tab category cycling staying stuck on `MotoGP™` after switching from 2027 to 2026/2025 by clearing `categories` on `step_season` and refetching per-season categories via `BgMessage::Categories`; aligned the left edge of the ` FINISHED ` pill box with `Next Event`/`Next Session`; replaced zero-height `Row::default()` with 1-row blank spacers (`Row::new([Cell::from("")])`) and rendered flush-left full-width non-classified section headers (`DNF → NC → DNS → DSQ`) via `render_table_section_headers`.

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{app.rs,views/{mod,live,calendar}.rs}`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (52 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#018] Group non-classified riders (DNF/NC/DNS/DSQ) with dimmed rows and headers, and align Live banner in two exact columns

- **Timestamp (UTC)**: 2026-12-02T16:24:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-nonclassified-groups-and-banner-align`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#018`

### Summary
Added `NonClassifiedGroup` (`DNF`, `NC`, `DNS`, `DSQ`) + `GroupedRiderIndices` separating non-classified riders in both Session Classifications and Live Timing with a blank spacer row, localized EN/FR section headers, `Modifier::DIM` styling (keeping official racing number badges), and exact logical-to-visual `TableState` selection mapping; aligned the Live banner into two exact columns (`FINISHED`/`LIVE` with `Next Event`/`Next Session`, and both event descriptions starting at the exact same column).

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{domain/mod.rs,i18n/mod.rs,lib.rs}`, `crates/gpterm-tui/src/{theme.rs,views/{mod,calendar,live}.rs}`, tests

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (51 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#017] Display both client local time and circuit local time in Live Next Event and Calendar Event Details

- **Timestamp (UTC)**: 2026-12-02T13:32:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-client-and-track-local-time`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#017`

### Summary
Added `DualTimeDisplay` + `parse_iso_fixed_offset` (handling both RFC 3339 and colonless Pulselive `+0700` Broadcast offsets), enriched `EventDetail` sessions with true Broadcast `date_start` timestamps (zero extra network calls), and displayed both client time (`Your time` / `Votre heure` with `UTC±X`) and circuit local time (`Track time` / `Heure circuit`) in Live `Next Event` (compact banner + `Details & Visuals`) and Calendar → Event `Details & Visuals`, automatically omitting duplicate output when client and circuit share the same UTC offset.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{domain/mod.rs,i18n/mod.rs,lib.rs,service.rs}`, `crates/gpterm-tui/src/views/{mod,live,calendar}.rs`, tests

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (48 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#016] Highlight Live session states with high-contrast badges and adaptive titles, move Standby indicator to table border, and format local 24h `HHhMM` times with automatic year

- **Timestamp (UTC)**: 2026-12-02T13:21:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-live-status-badge-and-24h-dates`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#016`

### Summary
Added `LiveSessionState` (`Live`, `RedFlag`, `Interrupted`, `Delayed`, `Finished`) with high-contrast pill badges (`finished_badge`, `red_flag_badge`, `warning_pill_badge`) and adaptive table titles (`Last Session — Finished` / `Dernière Session — Terminée`, `Red Flag`, etc.); moved `[Standby • auto ...]` / `[Auto: 3s]` to the timing table top-right border opposite the title; switched local timestamps to unambiguous 24h `HHhMM` format with automatic `/YYYY` whenever the year differs from the current year.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{domain/mod.rs,i18n/mod.rs,lib.rs}`, `crates/gpterm-tui/src/{theme.rs,views/live.rs}`, tests

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (47 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#015] Strip turn badges in Braille circuits, add official circuit specs in `z` zoom, show explicit Live auto-refresh schedule, and handle `"CURRENT"` event status

- **Timestamp (UTC)**: 2026-12-02T12:59:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-clean-braille-specs-and-refresh-info`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#015`

### Summary
Filtered out `#444444` turn-number circles and interior `#c6c6c6` numerals in `render_braille_circuit` so Braille maps stay clean without overlap or blurry subpixel text; added `CircuitSpecs` (length, corners L/R, longest straight, width) to `EventDetail`/`LiveTimingSnapshot` and rendered them in the `z` zoom popup; surfaced explicit Live auto-refresh scheduling (`[Auto: 3s]` / `[Standby • auto DD/MM HH:MM]` + `Details & Visuals` resume timing) with clip-free banner fitting; added `"CURRENT"` event status priority (`robschmitt/MotoGP-API#6`) and documented issues `#5` & `#6` in `api-reference.md`.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{domain/mod.rs,i18n/mod.rs,lib.rs,service.rs}`, `crates/gpterm-tui/src/{app.rs,images.rs,views/{circuit_zoom,live}.rs}`, tests, `.agents/context/api-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (46 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#014] Add colored 2x4 Braille circuits, `z` zoom popup with legends, Next Event flag/circuit/categories, aligned Live banner, and distinct HTTP 424 notice

- **Timestamp (UTC)**: 2026-12-02T12:29:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-circuit-braille-zoom-and-polish`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#014`

### Summary
Aligned `Next Event:` with `FINISHED` in Live banner; added country flag, circuit name, and test categories to `Next Event` and Calendar/Event details; implemented 2×4 colored Unicode Braille circuit rendering in Halfblocks mode + `z` fullscreen circuit zoom popup with compact/full official marker legends (`FL/I1-I3`, `Speed Trap`, corners); distinguished upstream `HTTP 424` API blocks (`api_blocked: true`) from empty unpublished standings.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{domain/mod.rs,i18n/mod.rs,service.rs}`, `crates/gpterm-tui/src/{app,images,input,lib}.rs`, `crates/gpterm-tui/src/views/{mod,live,calendar,standings,help}.rs`, tests, `docs/tui-guide.md`, `.agents/context/api-reference.md`
- `[NEW]` `crates/gpterm-tui/src/views/circuit_zoom.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (44 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#013] Lock Live tab, add smart Standby polling, Next countdown, Live weather, contextual footer, emoji flags toggle, and HTTP 424 standings handling

- **Timestamp (UTC)**: 2026-12-02T11:58:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-smart-live-and-ux-polish`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#013`

### Summary
Locked Live tab season/category with contextual per-tab footer (`[ Prev Season  ] Next Season`), added smart Standby live polling (active only during live sessions or T-2 min window), cross-category Next session/event + ticking countdown (`format_countdown` omitting leading zero units), best-effort Live `TrackWeather` enrichment, default emoji flags + `--ascii-flags`, cleared stale standings on sub-tab/error transitions, handled HTTP `424` gracefully as empty standings, and simplified derived standings note.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{config/mod.rs,domain/mod.rs,i18n/mod.rs,lib.rs,service.rs}`, `crates/gpterm-tui/{Cargo.toml,src/app.rs,src/views/{mod,live,standings,calendar,riders,help}.rs}`, `crates/gpterm/src/{cli,runner}.rs`, tests, `docs/tui-guide.md`, `.agents/context/api-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (43 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#012] Fix TUI rendering glitches: ISO tags, clear redraw, ellipsis truncation, sub-tab underline, circuit alpha compositing, and contextual Starting Grid

- **Timestamp (UTC)**: 2026-12-02T11:25:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/tui-ui-rendering-and-ux`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#012`

### Summary
Replaced Unicode flag emojis in TUI with fixed-width `[ISO]` tags + `terminal.clear()` on view/season changes + empty 2027 calendar hint; added dynamic `…` truncation and 2-space column spacing across all tables; restricted Standings sub-tab underline strictly to text; prioritized `info.svg` circuits and alpha-composited transparent PNGs/SVGs to eliminate white squares; scoped Event Starting Grid to `RAC`/`SPR` sessions with dynamic height sizing.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{assets/flag.rs,assets/mod.rs,i18n/mod.rs,lib.rs,service.rs}`, `crates/gpterm-tui/src/{app,images}.rs`, `crates/gpterm-tui/src/views/{mod,live,standings,calendar,riders,teams}.rs`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (40 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#011] Implement interactive Ratatui TUI, PNG/SVG image pipeline, TrackWeather panels, and CLI deep-linking

- **Timestamp (UTC)**: 2026-12-01T21:35:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-ratatui-and-deep-link`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#011`

### Summary
Implemented `gpterm-tui` (Ratatui + Crossterm + `ratatui-image` + pure-Rust `resvg` SVG rasterizer), transparent terminal theme with official 24-bit MotoGP colors, 5 tabs + drill-down with `TrackWeather` cards and 2027+ qualifying cutoffs, default CLI -> TUI deep-linking in `gpterm`, deterministic `TestBackend` & image decoding tests, and `docs/tui-guide.md`.

### Files Changed
- `[MOD]` `Cargo.toml`, `Cargo.lock`, `crates/gpterm-tui/Cargo.toml`, `crates/gpterm-tui/src/lib.rs`, `crates/gpterm/src/{lib,runner}.rs`, `crates/gpterm/tests/cli.rs`, `docs/README.md`, `README.md`
- `[NEW]` `crates/gpterm-tui/src/{app,error,images,input,terminal,theme}.rs`, `crates/gpterm-tui/src/views/{mod,live,standings,calendar,riders,teams,help}.rs`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (35 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- Next: Milestone 4 (Broadcast Delay Sync, JSONL live recording & local replay, terminal charts, and alerts) branched from `develop`.
