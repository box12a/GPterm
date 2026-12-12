# GPterm Agent Journal — Latest Entries

> Rolling window of the **10 most recent agent modifications**. Always read this file at the start of every session. Full monthly archives live in `.agents/journal/YYYY-MM.md`.

## Active Issues & Known Gotchas

- **API v1 → v2 Cutover**: `GET /motogp/v1/results/standings` now returns `HTTP 410 Gone`; GPterm uses `GET /motogp/v2/results/world-standings` natively for Riders, Constructors, and Teams (`is_derived: false`, keeping derived aggregation only as a fallback for historical seasons lacking native rows). Full v1+v2 OpenAPI 3.1 docs live in the companion repository [box12a/motogp-api-docs](https://github.com/box12a/motogp-api-docs).
- **Distinct Category UUIDs Across APIs**: Results API, Broadcast `/teams`, and Broadcast `/events` use different category UUIDs — always bridge them via numeric `legacy_id` / `timing_id` (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
- **Host System Skill Directory**: `/skills/system/` is intentionally ignored in `.gitignore` and must not be deleted or modified.

---

## [2026-12#049] Counter-audit fixes for `v0.1.0`: eliminate `CategoriesFailed` hot-loop, filter `"0.000"` lap placeholders, clear `pending_select` on mouse sub-tab click, and fix `release-checklist.md` CLI commands

- **Timestamp (UTC)**: 2026-12-12T18:18:46Z
- **Agent**: `Antigravity`
- **Branch**: `fix/counter-audit-v0.1.0`
- **Scope**: `core`
- **Commit**: Linked via `Journal-Ref: 2026-12#049`

### Summary
Resolved 4 issues uncovered during the pre-`v0.1.0` counter-audit: prevented an infinite 100% CPU `CategoriesFailed` retry loop under `--offline` / network outages (and duplicate startup fetch via `BgMessage::Metadata`), required a non-zero digit in `LiveTimingSnapshot::has_recorded_lap_activity()` so Pulselive `"0.000"` pre-grid placeholders never drop Live polling to Standby, cleared `pending_select` in `TuiApp::select_sub_tab()` on mouse clicks, and fixed Clap subcommands/`--dev`/`L` in `docs/release-checklist.md`.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/domain/mod.rs`, `crates/gpterm-core/tests/core_tests.rs`, `crates/gpterm-tui/src/app.rs`, `docs/release-checklist.md`

### Verification
- `cargo fmt`, `cargo clippy -D warnings`, `cargo test` (100 passed, 1 ignored), `cargo doc`, `GPTERM_CORE_CLEAN`, `PURE_RUSTLS_OK`, `ZERO_PANIC_MACROS`, `cargo build --release --locked` -> PASS

### Known Issues & Follow-ups
- Counter-audit signed off: `develop` is ready for `main` merge, `v0.1.0` tag, and push upon explicit user approval.

---

## [2026-12#048] Sync user guides, architecture blueprint, API reference, and CLI/cache docstrings with pre-v0.1.0 audit fixes

- **Timestamp (UTC)**: 2026-12-12T18:10:00Z
- **Agent**: `Antigravity`
- **Branch**: `docs/sync-pre-v0.1.0-docs`
- **Scope**: `docs`
- **Commit**: Linked via `Journal-Ref: 2026-12#048`

### Summary
Synchronized `README.md`, `docs/{tui-guide.md,cli-reference.md}`, `.agents/context/{architecture.md,api-reference.md}`, `crates/gpterm-core/src/cache/mod.rs`, and `crates/gpterm/src/cli.rs` with all Lot 1–4 behavioral and portability improvements (Red Flag/delayed-start polling, one-shot `r` vs startup `--refresh`, category reconciliation, bounded LRU/Braille cache, linear `FlagSafeBackend`, `tokio::select!` + `SIGTERM`/`SIGHUP`, `WT_SESSION`/`Apple_Terminal` color detection, `open::that_detached`, atomic disk cache, and null-safe DTOs).

### Files Changed
- `[MOD]` `README.md`, `docs/{tui-guide.md,cli-reference.md}`, `.agents/context/{architecture.md,api-reference.md}`, `crates/gpterm-core/src/cache/mod.rs`, `crates/gpterm/src/cli.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (100 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- Documentation is now 100% aligned with `develop` for the pre-`v0.1.0` counter-audit.

---

## [2026-12#047] Lot 4 pre-v0.1.0 fixes: async `tokio::select!` event loop, `SIGTERM`/`SIGHUP` terminal cleanup, cross-platform `ColorMode`/`open`, release checklist & Milestone 4 `LiveEngine` plan

- **Timestamp (UTC)**: 2026-12-12T18:05:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/cross-platform-portability`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#047`

### Summary
Resolved Lot 4 pre-v0.1.0 findings (P2-1, P2-2, P2-3, P2-7) and added release/architecture docs: refactored `run_tui` to pure async `tokio::select!` (`crossterm/event-stream`, `rx.recv()`, `SIGTERM`/`SIGHUP`/`Ctrl+C` via `tokio/signal`); added `cursor::Show` in `restore_terminal_best_effort()` and `Once` panic hook guard; fixed `ColorMode::detect` for Windows Terminal (`WT_SESSION`), macOS `Terminal.app`, `foot`, and `rio`; switched external visual opening (`o`) to `open::that_detached` (`ShellExecuteW` on Windows, zero Unix zombies); added `docs/release-checklist.md` and Milestone 4 `LiveEngine` section in `.agents/context/architecture.md`.

### Files Changed
- `[NEW]` `docs/release-checklist.md`
- `[MOD]` `Cargo.toml`, `Cargo.lock`, `crates/gpterm-tui/Cargo.toml`, `crates/gpterm-tui/src/{app.rs,images.rs,terminal.rs,theme.rs}`, `crates/gpterm-tui/tests/tui_render.rs`, `docs/README.md`, `.agents/context/architecture.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (100 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` (`GPTERM_CORE_CLEAN`), `PURE_RUSTLS_OK` -> PASS

### Known Issues & Follow-ups
- All 4 pre-v0.1.0 fix lots integrated on `develop`; ready for user counter-audit and release validation via `docs/release-checklist.md`.

---

## [2026-12#046] Lot 3 pre-v0.1.0 fixes: category reconciliation, bounded LRU image & Braille caches, O(N) `FlagSafeBackend`, Live `↗` links, and MotoE Teams support

- **Timestamp (UTC)**: 2026-12-12T17:58:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/tui-memory-rendering`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#046`

### Summary
Resolved Lot 3 pre-v0.1.0 findings (P1-2, P1-3, P1-7, P2-4, P2-5): automatic category reconciliation on season step (`2026 Moto2™ -> 2027 MotoGP™`), bounded 24-entry LRU RAM image cache with single-mode storage + zero-copy `as_rgb8()` + 8-entry Braille frame cache, linear $O(N)$ `FlagSafeBackend::draw`, Live `↗` links passing `event_short_name` + `season_year`, and dynamic Broadcast category resolution for `MotoE™` in `Teams`.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/service.rs`, `crates/gpterm-core/tests/core_tests.rs`
- `[MOD]` `crates/gpterm-tui/src/{app.rs,images.rs,lib.rs,terminal.rs,views/live.rs,views/mod.rs}`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (97 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- Proceed to Lot 4 (`fix/cross-platform-portability`: P2-1, P2-2, P2-3, P2-7 + `docs/release-checklist.md` + Milestone 4 `LiveEngine` architecture plan).

---

## [2026-12#045] Lot 2 pre-v0.1.0 fixes: atomic disk cache writes, lightweight live enrichment, one-shot Refresh, task cancellation, and body-drop HTTP retries

- **Timestamp (UTC)**: 2026-12-12T17:50:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/cache-concurrency`
- **Scope**: `cache`
- **Commit**: Linked via `Journal-Ref: 2026-12#045`

### Summary
Resolved Lot 2 pre-v0.1.0 findings (P1-4, P1-5, P1-6, P2-6): unique PID+seq `atomic_write` across `DiskCache` (including `touch_asset`), lightweight `live_timing` weather/schedule enrichment with 60s in-memory cache (zero `/grid`/`/riders`/`/teams` polls every 3s), one-shot `r` Refresh & startup-only `--refresh` via `MotoGpService::with_policy`, `JoinHandle::abort()` on superseded fetches, abandoned `pending_select` cleanup, non-caching of transient history errors, and `source.is_body()` HTTP retries.

### Files Changed
- `[MOD]` `crates/gpterm-api/src/error.rs`, `crates/gpterm-api/tests/http_client.rs`
- `[MOD]` `crates/gpterm-core/src/{cache/mod.rs,service.rs}`, `crates/gpterm-core/tests/core_tests.rs`
- `[MOD]` `crates/gpterm-tui/src/app.rs`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (92 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- Proceed to Lot 3 (`fix/tui-memory-rendering`: P1-2, P1-3, P1-7, P2-4, P2-5).

---

## [2026-12#044] Lot 1 pre-v0.1.0 fixes: live polling safety across Red Flag / delayed starts, UTF-8 hex guard, null-safe DTOs, and CLI live badges

- **Timestamp (UTC)**: 2026-12-12T17:45:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/live-timing-safety`
- **Scope**: `core`
- **Commit**: Linked via `Journal-Ref: 2026-12#044`

### Summary
Resolved Lot 1 pre-v0.1.0 audit blockers (P0-1, P0-2, P0-3, P1-1): case-insensitive live status + polling maintained across `RedFlag`/`Interrupted`/`Delayed` + accurate CLI badges; decoupled `active_schedule_slot` (`[start - 2m, end + 15m]`) from `next_up` with smart post-flag Standby; ASCII guard in `RgbColor::parse_hex()` eliminating UTF-8 slice panics; and `deserialize_null_default` across all non-`Option` DTO fields in `gpterm-api`.

### Files Changed
- `[MOD]` `crates/gpterm-api/src/models/{live_timing.rs,results.rs,broadcast.rs}`, `crates/gpterm-api/tests/http_client.rs`
- `[MOD]` `crates/gpterm-core/src/{assets/color.rs,domain/mod.rs,service.rs,lib.rs}`, `crates/gpterm-core/tests/core_tests.rs`
- `[MOD]` `crates/gpterm-tui/src/app.rs`, `crates/gpterm-tui/tests/tui_render.rs`
- `[MOD]` `crates/gpterm/src/output/{ansi.rs,table.rs}`, `crates/gpterm/tests/cli.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (86 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- Proceed to Lot 2 (`fix/cache-concurrency`: P1-4, P1-5, P1-6, P2-6).

---

## [2026-12#043] Pre-release polish: OS-specific Quick Start (Linux/Windows/macOS/BSD), doc sync, `.gitignore` hardening, and local-path cleanup

- **Timestamp (UTC)**: 2026-12-12T15:54:04Z
- **Agent**: `Antigravity`
- **Branch**: `chore/pre-release-docs-and-cleanup`
- **Scope**: `docs`
- **Commit**: Linked via `Journal-Ref: 2026-12#043`

### Summary
Prepared the repository for public GitHub release and pre-release code audit: split `README.md` Quick Start into per-platform guides (Linux tested on Arch, Windows tested, macOS & BSD community-supported via pure-Rust `rustls`), synced `docs/{README,tui-guide,cli-reference}.md` and `NoteGraphicsTerminalPhotos` (adding Rio) with the latest Live telemetry & v2 Standings features, removed personal `docs/screenshots/README.md`, hardened `.gitignore`, and replaced all local filesystem paths in `.agents/` with the public GitHub URL `https://github.com/box12a/motogp-api-docs`.

### Files Changed
- `[DEL]` `docs/screenshots/README.md`
- `[MOD]` `README.md`, `docs/{README.md,cli-reference.md,tui-guide.md}`, `.gitignore`, `.agents/context/api-reference.md`, `crates/gpterm-core/src/i18n/mod.rs`

### Verification
- Zero local filesystem paths in tracked files; `cargo fmt`, `cargo clippy -D warnings`, `cargo test` (81 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- Ready for pre-release code audit before merging `develop` into `main` and tagging `v0.1.0`.

---

## [2026-12#042] Add `README.md` hero screenshot (`gpterm.png`) and 2×3 feature screenshot gallery

- **Timestamp (UTC)**: 2026-12-12T15:31:04Z
- **Agent**: `Antigravity`
- **Branch**: `docs/readme-screenshots-gallery`
- **Scope**: `docs`
- **Commit**: Linked via `Journal-Ref: 2026-12#042`

### Summary
Integrated all 7 official Rio Terminal screenshots (`gpterm.png` fullscreen hero plus the 2×3 gallery of `live.png`, `standings.png`, `calendar.png`, `calendar-event.png`, `event.png`, and `riders.png`) into `README.md` with exact CLI deep-link captions, and updated `docs/screenshots/README.md` to index all 7 captures.

### Files Changed
- `[NEW]` `docs/screenshots/{gpterm,live,standings,calendar,calendar-event,event,riders}.png`
- `[MOD]` `README.md`, `docs/screenshots/README.md`

### Verification
- Verified all 7 image paths exist under `docs/screenshots/` and match every link in `README.md` and `docs/screenshots/README.md`.

### Known Issues & Follow-ups
- None.

---

## [2026-12#041] Toggle Live footer `Space Auto` / red `Space Manual` indicator and resolve Cargo manifest & yanked lockfile warnings

- **Timestamp (UTC)**: 2026-12-12T15:07:56Z
- **Agent**: `Antigravity`
- **Branch**: `fix/tui-manual-footer-and-cargo-warnings`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#041`

### Summary
Updated the contextual Live footer to toggle dynamically between `Space Auto` / `Espace Auto` and bold MotoGP-red `Space Manual` / `Espace Manuel` (`TuiTheme::manual_refresh_indicator`, routed through `gpterm-core` i18n `FooterAutoRefreshOn` / `FooterAutoRefreshOff`) when auto-refresh is paused. Fixed all new Cargo warnings after toolchain update: inherited `keywords.workspace = true` and `categories.workspace = true` in `crates/gpterm/Cargo.toml`, removed unused `chrono` dependency from `crates/gpterm-api/Cargo.toml`, and updated yanked `serde`/`serde_core`/`serde_derive` (`1.0.229 -> 1.0.230`) and `pin-project-lite` (`0.2.18 -> 0.2.19`) in `Cargo.lock`.

### Files Changed
- `[MOD]` `Cargo.lock`, `crates/gpterm/Cargo.toml`, `crates/gpterm-api/Cargo.toml`, `crates/gpterm-core/src/i18n/mod.rs`, `crates/gpterm-tui/src/{theme.rs,views/mod.rs}`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (81 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#040] Enrich Live `Details & Visuals` with session metadata (`session_name`, `date_formatted`, race `total_laps`) and selected rider telemetry (`bike_name`, best-lap number, leader/prev gap, pit/track status)

- **Timestamp (UTC)**: 2026-12-12T15:01:12Z
- **Agent**: `Antigravity`
- **Branch**: `feat/live-details-telemetry`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#040`

### Summary
Extended `LiveTimingSnapshot` (`session_name`, `total_laps`) and `LiveRiderRow` (`best_lap_num`, `track_status`) with backwards-compatible `#[serde(default)]` fields mapped from `GET /motogp/v1/timing-gateway/livetiming-lite`, added EN/FR i18n keys in `gpterm-core`, and enriched the Live `Details & Visuals` panel with session name/date, scheduled GP race distance (laps), and per-rider bike, best lap number (`Lap X/Y`), leader + previous gap, and live track/pit status.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{domain/mod.rs,i18n/mod.rs,service.rs}`, `crates/gpterm-core/tests/core_tests.rs`, `crates/gpterm-tui/src/views/live.rs`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (80 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- None.
