# GPterm Agent Journal — Latest Entries

> Rolling window of the **10 most recent agent modifications**. Always read this file at the start of every session. Full monthly archives live in `.agents/journal/YYYY-MM.md`.

## Active Issues & Known Gotchas

- **API v1 → v2 Cutover**: `GET /motogp/v1/results/standings` now returns `HTTP 410 Gone`; GPterm uses `GET /motogp/v2/results/world-standings` natively for Riders, Constructors, and Teams (`is_derived: false`, keeping derived aggregation only as a fallback for historical seasons lacking native rows). Full v1+v2 OpenAPI 3.1 docs live in the companion repository [box12a/motogp-api-docs](https://github.com/box12a/motogp-api-docs).
- **Distinct Category UUIDs Across APIs**: Results API (`/results/categories`), Broadcast `/teams`, and Broadcast `/events` each use separate UUID namespaces (never pass Broadcast `/events` UUIDs into `/teams`!). `500cc` shares Results `legacy_id = 3` with MotoGP and emits `-1` on Broadcast career steps (`broadcast_teams_category_uuid` matches `"500cc"` by name first; category IDs use `deserialize_opt_u32_lossy`).
- **Host System Skill Directory**: `/skills/system/` is intentionally ignored in `.gitignore` and must not be deleted or modified.

---

## [2026-12#052] Fix Moto3/MotoE/historical Broadcast `/teams` category UUIDs and `-1` `legacy_id` deserialization

- **Timestamp (UTC)**: 2026-12-12T18:53:09Z
- **Agent**: `Antigravity`
- **Branch**: `fix/core-moto3-broadcast-uuid`
- **Scope**: `core`
- **Commit**: Linked via `Journal-Ref: 2026-12#052`

### Summary
Fixed an `HTTP 404` bug that left Moto3 `Riders` and `Teams` rosters empty across seasons by replacing the wrong Moto3 Broadcast `/teams` UUID (`ac7a8466-...`) with the live-verified UUID (`1ab203aa-e292-4842-8bed-971911357af1`), adding live-verified `/teams` UUIDs for `MotoE™`, `500cc` (name-matched before `legacy_id: 3`), `250cc`, and `125cc`, removing the broken `/events` UUID fallback, restricting the `/riders` fallback to `season.is_current`, and deserializing negative `-1` category `legacy_id` sentinels lossily in `gpterm-api`.

### Files Changed
- `[MOD]` `crates/gpterm-api/src/models/{broadcast.rs,results.rs}`, `crates/gpterm-api/tests/deserialization.rs`, `crates/gpterm-core/src/service.rs`, `crates/gpterm-core/tests/core_tests.rs`, `.agents/context/api-reference.md`

### Verification
- `cargo fmt`, `cargo clippy -D warnings`, `cargo test` (104 passed, 1 ignored), `cargo doc`, `GPTERM_CORE_CLEAN`, `ZERO_PANIC_MACROS` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#051] Fix 250ms `EventStream::now_or_never()` input latency bug and clear stale background `HitMap` zones in zoom/help popups

- **Timestamp (UTC)**: 2026-12-12T18:35:08Z
- **Agent**: `Antigravity`
- **Branch**: `fix/tui-eventstream-input-latency`
- **Scope**: `tui`
- **Commit**: Linked via `Journal-Ref: 2026-12#051`

### Summary
Eliminated a 250ms–500ms input latency and missed/double-toggled zoom bug caused by `EventStream::next().now_or_never()` poisoning Crossterm 0.29's background reader thread with a no-op waker. Switched burst draining to non-blocking `crossterm::event::poll(Duration::ZERO)` + `event::read()`, exited burst draining immediately on popup toggle (`z`/`?`), cleared stale background `HitMap` click targets inside `circuit_zoom::render` and `help::render`, and added a popup hit-map isolation regression test.

### Files Changed
- `[MOD]` `crates/gpterm-tui/src/{app.rs,views/circuit_zoom.rs,views/help.rs}`, `crates/gpterm-tui/tests/tui_render.rs`

### Verification
- `cargo fmt`, `cargo clippy -D warnings`, `cargo test` (101 passed, 1 ignored), `cargo doc`, `GPTERM_CORE_CLEAN`, `PURE_RUSTLS_OK`, `ZERO_PANIC_MACROS` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#050] Polish final `.agents/context/` details for `v0.1.0` (`api-reference.md`, `product-spec.md`, `architecture.md`)

- **Timestamp (UTC)**: 2026-12-12T18:25:03Z
- **Agent**: `Antigravity`
- **Branch**: `docs/polish-agent-context-v0.1.0`
- **Scope**: `docs`
- **Commit**: Linked via `Journal-Ref: 2026-12#050`

### Summary
Cleaned up the last three stale Milestone 1 phrasing remnants in `.agents/context/`: updated `api-reference.md` to reference v2 `world-standings` and note the v1 `424 -> 410` supersession, aligned `product-spec.md` default launch wording with the Live + Next Event dashboard behavior, and added `clippy.toml` to the root workspace tree in `architecture.md`.

### Files Changed
- `[MOD]` `.agents/context/{api-reference.md,architecture.md,product-spec.md}`

### Verification
- Docs-only polish; verified links and consistency across all user, technical, and agent docs.

### Known Issues & Follow-ups
- All documentation is 100% synchronized with `develop` and ready for `v0.1.0` release.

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
