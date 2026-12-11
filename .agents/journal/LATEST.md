# GPterm Agent Journal — Latest Entries

> Rolling window of the **10 most recent agent modifications**. Always read this file at the start of every session. Full monthly archives live in `.agents/journal/YYYY-MM.md`.

## Active Issues & Known Gotchas

- **API v1 → v2 Cutover**: `GET /motogp/v1/results/standings` now returns `HTTP 410 Gone`; GPterm uses `GET /motogp/v2/results/world-standings` natively for Riders, Constructors, and Teams (`is_derived: false`, keeping derived aggregation only as a fallback for historical seasons lacking native rows). Full v1+v2 OpenAPI 3.1 docs live in sibling repo `/media/NVME-500Go/Programmation/motogp-api-docs`.
- **Distinct Category UUIDs Across APIs**: Results API, Broadcast `/teams`, and Broadcast `/events` use different category UUIDs — always bridge them via numeric `legacy_id` / `timing_id` (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
- **Host System Skill Directory**: `/skills/system/` is intentionally ignored in `.gitignore` and must not be deleted or modified.

---

## [2026-12#030] Add dynamic OSC 22 mouse pointer shape (`pointer`/`default`) and `btop`-style visual hover highlighting on clickable TUI controls

- **Timestamp (UTC)**: 2026-12-11T20:11:11Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-mouse-hover-and-osc22`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#030`

### Summary
Added deduplicated OSC 22 mouse pointer shape updates (`PointerShape::Pointer` hand over clickable controls/rows, `PointerShape::Default` arrow elsewhere, panic-safe `\x1b]22;\x1b\\` reset on exit) plus `btop`-style `TuiTheme::hover_item` highlighting on hovered top tabs, Standings sub-tabs, `(z)`/`(o)` visual controls, and footer buttons (only marking dirty when the hovered control actually changes).

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{app,lib,terminal,theme}.rs`, `crates/gpterm-tui/src/views/{mod,standings}.rs`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (70 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#029] Add full `btop`/`htop`-style mouse interaction (clickable tabs, sub-tabs, rows, visuals, footer, double-click drill-down, contextual wheel, right-click back, and `--no-mouse`)

- **Timestamp (UTC)**: 2026-12-11T20:03:35Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-mouse-interaction`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#029`

### Summary
Added full `btop`/`htop`-style mouse support powered by a render-time `HitMap`: clickable header tabs, Standings sub-tabs, table rows (including mapped Live/Session non-classified groups), circuit/photo previews (`z` / `o`), and footer actions; double-click drill-down on Calendar & Event Sessions; contextual left/right wheel scrolling; right-click back / popup close + outside-popup click dismiss; panic-safe `EnableMouseCapture`/`DisableMouseCapture` in `TerminalGuard`; and `--no-mouse` CLI opt-out.

### Files Changed
- `[MOD]` `crates/gpterm/src/{cli,runner}.rs`, `crates/gpterm-tui/src/{app,input,lib,terminal}.rs`, `crates/gpterm-tui/src/views/{calendar,circuit_zoom,help,live,mod,riders,standings,teams}.rs`, tests, `docs/{cli-reference,tui-guide}.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (69 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#028] Eliminate full-screen clears via pure incremental dirty-flag rendering, DEC Mode 2026 atomic diffs, and cache-coalesced transitions

- **Timestamp (UTC)**: 2026-12-11T19:42:23Z
- **Agent**: `Antigravity`
- **Branch**: `perf/tui-incremental-dirty-redraw`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#028`

### Summary
Removed legacy full-screen `\x1b[2J` clears across tabs, sub-tabs, seasons, categories, popups (`?`, `z`, `D`), locale switches, async fetches, Live auto-refresh, and image decoding (reserving clears strictly for `Ctrl+L` and native Kitty/Sixel/iTerm2 overlays); kept previous rows visible during season fetches (clearing only on errors); converted `run_tui` to an event-driven dirty-flag loop with `Event::Resize` support, 1 Hz Live countdown ticks, and 12ms disk-cache coalescing; wrapped all `FlagSafeBackend::draw` diffs in DEC Mode 2026.

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{app.rs,terminal.rs}`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (67 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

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
