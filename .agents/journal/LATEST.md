# GPterm Agent Journal — Latest Entries

> Rolling window of the **10 most recent agent modifications**. Always read this file at the start of every session. Full monthly archives live in `.agents/journal/YYYY-MM.md`.

## Active Issues & Known Gotchas

- **API v1 → v2 Cutover**: `GET /motogp/v1/results/standings` now returns `HTTP 410 Gone`; GPterm uses `GET /motogp/v2/results/world-standings` natively for Riders, Constructors, and Teams (`is_derived: false`, keeping derived aggregation only as a fallback for historical seasons lacking native rows). Full v1+v2 OpenAPI 3.1 docs live in sibling repo `/media/NVME-500Go/Programmation/motogp-api-docs`.
- **Distinct Category UUIDs Across APIs**: Results API, Broadcast `/teams`, and Broadcast `/events` use different category UUIDs — always bridge them via numeric `legacy_id` / `timing_id` (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
- **Host System Skill Directory**: `/skills/system/` is intentionally ignored in `.gitignore` and must not be deleted or modified.

---

## [2026-12#034] Historical seasonal Riders from `/teams`, Broadcast `legacy_id` team history bridge, exact link hitboxes + drag-to-copy (OSC 52) + `m` mouse toggle, info banners, Live layout polish, and README credits

- **Timestamp (UTC)**: 2026-12-12T13:13:03Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-ux-polish-and-historical-riders`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#034`

### Summary
Built true historical per-season `Riders` rosters from Broadcast `/teams` (fixing Pulselive `/riders` ignoring `seasonYear`), bridged Broadcast `legacy_id` + canonical franchise matching for historical team standings, hid `c Cat` on single-category seasons (e.g. 2027) with temporary `ℹ` info banners for locked shortcuts and missing riders/teams, restricted `↗` link hitboxes strictly to link text, added click-drag OSC 52 clipboard copy + `m` mouse capture toggle, polished Live `Details & Visuals` (event flag, centered circuit title, zero-gap dynamic HD/Braille circuit height, `Weather → Rider → ─── → Next Event` order) and wide Live top banner deduplication, and added API documentation credits (`box12a/motogp-api-docs`, `robschmitt/MotoGP-API`) to `README.md`.

### Files Changed
- `[MOD]` `README.md`, `docs/tui-guide.md`, `crates/gpterm-core`, `crates/gpterm-tui`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (78 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#033] Add clickable cross-view links in `Details & Visuals`, navigation history (`Backspace` / `Alt+←`), and clickable previous championship history for Riders & Teams

- **Timestamp (UTC)**: 2026-12-12T12:17:54Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-cross-links-and-history`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#033`

### Summary
Added clickable `↗` cross-view links inside `Details & Visuals` (`Live` Event/Rider/Team, `Standings` Rider/Team, `Calendar → Session` Rider/Team, `Riders` Team, `Teams` Roster Riders), a multi-step Back navigation history (`Backspace` / `Alt+←` / right-click / contextual `⌫ Back` footer button) with `PendingSelect` fuzzy auto-highlight, and clickable **Previous Championships** history for Riders (via `GET /motogp/v1/riders/{legacyId}/statistics` handling Moto2/Moto3 rookies & multi-year paddock gaps) and Teams (via cached v2 team standings with sponsor-resilient matching).

### Files Changed
- `[NEW]` `crates/gpterm-api/tests/fixtures/broadcast_rider_statistics_bulega.json`
- `[MOD]` `crates/gpterm-api`, `crates/gpterm-core`, `crates/gpterm-tui`, `.agents/context/api-reference.md`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (75 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#032] Document graphics-capable terminal recommendation (tested with Rio Terminal) in `README.md` and `docs/tui-guide.md`

- **Timestamp (UTC)**: 2026-12-11T20:27:11Z
- **Agent**: `Antigravity`
- **Branch**: `docs/recommend-graphics-terminals`
- **Scope**: `docs`
- **Commit**: Linked via `Journal-Ref: 2026-12#032`

### Summary
Added a **Recommended Terminals** section to `README.md` and updated `docs/tui-guide.md` recommending a graphics-capable terminal for HD inline photos and smooth mouse/hover feedback (tested with **Rio Terminal**; Kitty, Ghostty, WezTerm, Foot, and iTerm2 also expected to work), while clarifying text-only Braille + `o` OS viewer support.

### Files Changed
- `[MOD]` `README.md`, `docs/tui-guide.md`

### Verification
- Docs-only change; verified markdown formatting and links.

### Known Issues & Follow-ups
- None.

---

## [2026-12#031] Add subtle mouse-hover row background tint across all TUI tables

- **Timestamp (UTC)**: 2026-12-11T20:21:59Z
- **Agent**: `Antigravity`
- **Branch**: `feat/tui-table-row-hover`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#031`

### Summary
Added `TuiTheme::hover_row` (subtle dark slate tint, `UNDERLINED` in monochrome) and `style_row_hover` across all 8 TUI tables (Live, Standings Riders/BMW/Teams/Constructors, Calendar Events, Event Sessions, Session Classifications, Riders, Teams), keeping `selected_row` and `Details & Visuals` untouched until clicked and redrawing strictly when the hovered row changes.

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{app,theme}.rs`, `crates/gpterm-tui/src/views/{calendar,live,mod,riders,standings,teams}.rs`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/tui-guide.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (70 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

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
