# GPterm Agent Journal — Latest Entries

> Rolling window of the **10 most recent agent modifications**. Always read this file at the start of every session. Full monthly archives live in `.agents/journal/YYYY-MM.md`.

## Active Issues & Known Gotchas

- **API v1 → v2 Cutover**: `GET /motogp/v1/results/standings` now returns `HTTP 410 Gone`; GPterm uses `GET /motogp/v2/results/world-standings` natively for Riders, Constructors, and Teams (`is_derived: false`, keeping derived aggregation only as a fallback for historical seasons lacking native rows). Full v1+v2 OpenAPI 3.1 docs live in sibling repo `/media/NVME-500Go/Programmation/motogp-api-docs`.
- **Distinct Category UUIDs Across APIs**: Results API, Broadcast `/teams`, and Broadcast `/events` use different category UUIDs — always bridge them via numeric `legacy_id` / `timing_id` (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
- **Host System Skill Directory**: `/skills/system/` is intentionally ignored in `.gitignore` and must not be deleted or modified.

---

## [2026-12#027] Keep dual-color 2×4 Braille rider/team photos alongside `o` OS HD viewer, enforce default local Git author identity, and transfer commit history to `box12a`

- **Timestamp (UTC)**: 2026-12-11T19:24:12Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-keep-braille-photos-with-os-viewer`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#027`

### Summary
Restored inline dual-color 2×4 Braille rider/team photos and `z` fullscreen zoom on text-only terminals alongside the `o` OS HD viewer, Developer Mode graphics protocol display, `FlagSafeBackend` HD guard, and `--no-images` clean profile cards; documented using the default local Git identity (no `-c user.*` overrides) in `.agents/rules/commits-and-git.md` and rewrote `main` + `develop` commit author/committer history to `box12a`.

### Files Changed
- `[MOD]` `.agents/rules/commits-and-git.md`, `crates/gpterm-tui/src/app.rs`, `crates/gpterm-tui/src/views/{circuit_zoom,help,mod,riders,teams}.rs`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (66 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#026] Replace degraded text-mode rider/team photos with clean official-color cards, add `o` OS HD viewer launcher, show graphics protocol in Dev Mode, and safeguard `FlagSafeBackend` for native HD pixel protocols

- **Timestamp (UTC)**: 2026-12-11T19:11:26Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-native-photo-fallback-and-viewer`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#026`

### Summary
Replaced degraded text-mode rider/team photo rendering on non-graphics terminals (such as COSMIC Terminal) with clean official-color profile cards while keeping Braille circuit maps, added cross-platform `o` shortcut (`xdg-open`/`open`/`start`) to open locally cached HD photos & circuit maps (`DiskCache::materialize_asset_file`), surfaced the detected graphics protocol (`Kitty HD`/`Sixel HD`/`iTerm2 HD`/`Text (Braille circuits)`) in Developer Mode (`D`), and safeguarded `FlagSafeBackend` so `\x1b[2K` flag row wipes never slice or re-transmit native Kitty/Sixel/iTerm2 pixel graphics.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{cache/mod.rs,service.rs,i18n/mod.rs}`, `crates/gpterm-tui/src/{app,error,images,input,lib,terminal}.rs`, `crates/gpterm-tui/src/views/{circuit_zoom,help,mod,riders,teams}.rs`, tests, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (66 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#025] Render rider portraits and team photos in dual-color 2×4 Unicode Braille on fallback terminals

- **Timestamp (UTC)**: 2026-12-11T18:54:47Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-braille-photo-renderer`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#025`

### Summary
Added `render_braille_photo` and wired `render_photo_box` to render rider portraits (`PhotoCrop::HeadAndShoulders` in side panel, `PhotoCrop::Full` in `z` fullscreen zoom) and team photos (`PhotoCrop::Full`) using dual-color 2×4 Unicode Braille on fallback terminals (doubling vertical resolution over 2×2 Quadrants), with transparent silhouette cutouts (`bg: Color::Reset`), adaptive 4×4 Bayer dithering on interior luminance clusters, uniform `' '` fill on flat cells, and stippled Braille fallback for `--no-color`.

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{images.rs,lib.rs}`, `crates/gpterm-tui/src/views/{mod.rs,circuit_zoom.rs}`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (64 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#024] Migrate GPterm standings to MotoGP API v2 `/motogp/v2/results/world-standings` (native Riders, Constructors, and Teams)

- **Timestamp (UTC)**: 2026-12-11T14:16:16Z
- **Agent**: `Antigravity`
- **Branch**: `feat/api-v2-world-standings`
- **Scope**: `api`
- **Commit**: Linked via `Journal-Ref: 2026-12#024`

### Summary
Migrated GPterm from retired `HTTP 410 Gone` `/v1/results/standings` to `GET /motogp/v2/results/world-standings` (`type=rider|constructor|team`) in `gpterm-api` and `gpterm-core`, unlocking live 2026 standings and native official FIM Constructors & Teams standings (`is_derived: false`, with automatic fallback to rider aggregation for historical seasons lacking native rows), captured 3 real 2026 fixtures, updated `.agents/context/api-reference.md`, and created the standalone `/media/NVME-500Go/Programmation/motogp-api-docs` repository (OpenAPI 3.1 + Markdown + examples + drift-check).

### Files Changed
- `[NEW]` `crates/gpterm-api/tests/fixtures/results_v2_world_standings_{riders,constructors,teams}_2026.json`
- `[MOD]` `crates/gpterm-api/src/{models/results.rs,client.rs,endpoints/results.rs}`, `crates/gpterm-core/src/service.rs`, tests, `.agents/context/api-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (63 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#023] Add surgical `FlagSafeBackend` line-clearing (restoring emoji flags everywhere) and 2×2 Quadrant photo rendering with rider head crop and `z` fullscreen zoom

- **Timestamp (UTC)**: 2026-12-11T13:32:12Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-flag-safe-lines-and-quadrant-photos`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#023`

### Summary
Implemented `FlagSafeBackend` wrapping `CrosstermBackend` with a shadow screen grid to atomically wipe (`\x1b[2K` inside DEC Mode 2026) and repaint only dirty rows that had/have Regional Indicator flag emojis—eliminating ghost letters on scrolled blank separator rows (e.g., before `NC`) with zero full-screen flash while restoring emoji flags in `Details & Visuals`; added optimal 2×2 solid Quadrant Block rendering (`render_quadrant_image`) with head-and-shoulders framing (`PhotoCrop::HeadAndShoulders`) for rider portraits and generalized `z` fullscreen zoom (`ZoomTarget::Photo`) to Riders and Teams.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/i18n/mod.rs`, `crates/gpterm-tui/src/{terminal,images,app,lib}.rs`, `crates/gpterm-tui/src/views/{mod,circuit_zoom,calendar,live,riders,standings,teams,help}.rs`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (60 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#022] Eliminate scroll screen flash, add slim left/right border scrollbars, and add Developer Mode (`D` / `--dev`) request tracing

- **Timestamp (UTC)**: 2026-12-11T13:12:34Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-smooth-scroll-and-dev-mode`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#022`

### Summary
Removed full-screen clear on row/details scrolling to eliminate flicker (keeping `Ctrl+L` for manual redraw and using fixed-width `[ISO]` tags inside `Details & Visuals` while preserving emoji flags in tables/banner); integrated slim `┃`/`│` border scrollbars (no arrows) onto both left main tables and right `Details & Visuals` panels; added UI-agnostic `RequestTracer` in `gpterm-core` powering Developer Mode (`D` in TUI with bottom request drawer + `• DEV` badge; `--dev` in CLI writing traces to `stderr` while keeping `stdout` clean).

### Files Changed
- `[NEW]` `crates/gpterm-core/src/trace.rs`
- `[MOD]` `crates/gpterm-core/src/{lib.rs,service.rs,i18n/mod.rs}`, `crates/gpterm-tui/src/{app,input}.rs`, `crates/gpterm-tui/src/views/{mod,live,calendar,standings,riders,teams,help}.rs`, `crates/gpterm/src/{cli,runner}.rs`, tests, `docs/{tui-guide,cli-reference}.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (57 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#021] Add scrollable Details & Visuals panel with automatic Scrollbar, PgUp/PgDn/J/K shortcuts, and full Starting Grid

- **Timestamp (UTC)**: 2026-12-02T17:42:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-scrollable-details-panel`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#021`

### Summary
Added direct `Details & Visuals` scrolling (`PageUp`/`PageDown`, `K`/`J`, `Shift+↑`/`↓`) across all 5 tabs with an automatic Ratatui vertical `Scrollbar` and overflow hint (`↓ PgDn / J` / `↑ PgUp / K`), keeping circuit maps and portraits pinned above, rendering the full Starting Grid (`Starting Grid (N)`), and auto-resetting scroll to top on selection/tab/season changes.

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{input.rs,app.rs}`, `crates/gpterm-tui/src/views/{mod,live,calendar,standings,riders,teams,help}.rs`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (54 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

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
