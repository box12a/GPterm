# GPterm — Architecture Blueprint

This document defines the modular Rust workspace architecture powering the TUI + CLI today and designed for graphical applications (desktop, tablet, mobile) tomorrow.

---

## 1. Implemented Cargo Workspace Layout

```text
GPterm/
├── Cargo.toml                      # Workspace root, shared dependencies & [workspace.lints]
├── Cargo.lock                      # Tracked (binary application)
├── clippy.toml                     # Strict Clippy thresholds & pedantic settings
├── rustfmt.toml                    # Consistent formatting rules (Edition 2024)
├── AGENTS.md                       # Master agent governance
├── CLAUDE.md                       # Pointer to AGENTS.md
├── .cursor/rules/gpterm.mdc        # Pointer to AGENTS.md
├── .agents/                        # Rules, context, skills, modification journal
├── docs/                           # User guides, ADRs, screenshots
└── crates/
    ├── gpterm-api/                 # HTTP client, MotoGP Pulselive DTOs, fixtures, wiremock tests
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── client.rs           # MotoGpClient trait + MotoGpHttpClient (reqwest + rustls, retries, ETag)
    │   │   ├── error.rs            # ApiError (thiserror)
    │   │   ├── types.rs            # Strongly typed UUIDs, SeasonYear, SessionKind, Etag, ConditionalResponse
    │   │   ├── endpoints/          # results.rs (v1 + v2 world-standings), broadcast.rs, live_timing.rs, assets.rs
    │   │   └── models/             # Defensive null-safe serde DTOs (common.rs, results.rs, broadcast.rs, live_timing.rs)
    │   └── tests/
    │       ├── fixtures/           # Recorded/sanitized real MotoGP API v1 & v2 JSON payloads
    │       ├── deserialization.rs  # Real fixture & degraded payload deserialization tests
    │       ├── http_client.rs      # wiremock routing, retry, ETag, and error tests
    │       └── live_smoke.rs       # #[ignore] live MotoGP API smoke test
    │
    ├── gpterm-core/                # Pure domain & UI-agnostic engine (ZERO TUI/CLI/OpenSSL deps)
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── service.rs          # MotoGpService<C> (caching, v2 standings, historical /teams -> riders,
    │   │   │                       #   rider/team championship history, Live enrichment + weather + next-up, DevTracer)
    │   │   ├── domain/             # Strongly typed domain models, multi-era WeekendFormat (incl. 2027+),
    │   │   │                       #   TrackWeather, DualTimeDisplay, NonClassifiedGroup, ChampionshipHistoryEntry
    │   │   ├── assets/             # Official hex color parser/contrast normalizer, ISO/IOC -> flag emoji
    │   │   ├── cache/              # OS-standard atomic disk cache (JSON TTL + ETag binary assets + materialize_asset_file)
    │   │   ├── config/             # config.toml schema & cross-platform ProjectDirs loader
    │   │   ├── i18n/               # Translation catalog (en, fr) and Locale / TextKey
    │   │   ├── app/                # UI-agnostic Route, StandingsKind, OutputFormat, Action & AppEvent types
    │   │   ├── trace.rs            # Developer Mode request/cache trace ring buffer (RequestTracer)
    │   │   └── error.rs            # CoreError (thiserror)
    │   └── tests/core_tests.rs     # In-memory FakeMotoGpClient unit & integration tests
    │
    ├── gpterm-tui/                 # Terminal UI frontend (Ratatui + Crossterm + ratatui-image + resvg)
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── app.rs              # TuiApp state, pure async tokio::select! + EventStream loop, signal shutdown,
    │   │   │                       #   task cancellation, bounded 24-image LRU + Braille cache, category reconciliation,
    │   │   │                       #   NavSnapshot history stack, PendingSelect auto-highlight, info banners
    │   │   ├── terminal.rs         # TerminalGuard (RAII, Once panic hook, cursor::Show cleanup, mouse capture),
    │   │   │                       #   linear O(N) FlagSafeBackend (DEC 2026 + surgical flag row wipes), OSC 22 PointerShape
    │   │   ├── theme.rs            # Transparent-bg MotoGP 24-bit TrueColor (incl. WT_SESSION/foot/rio) -> 256c -> Monochrome
    │   │   ├── images.rs           # PNG/JPG/WebP + resvg SVG decoder, zero-copy Braille circuit & photo renderer,
    │   │   │                       #   2×2 Quadrant renderer, detached OS HD viewer launcher (`o` via `open` crate)
    │   │   ├── input.rs            # Keybinding mapper, HitMap (clicks/hovers/scrolls), NavTarget cross-links
    │   │   ├── error.rs            # TuiError (thiserror)
    │   │   └── views/              # mod.rs, live.rs, standings.rs, calendar.rs, riders.rs, teams.rs,
    │   │                           #   circuit_zoom.rs, help.rs
    │   └── tests/tui_render.rs     # Deterministic Ratatui TestBackend render, mouse, hover & navigation tests
    │
    └── gpterm/                     # Main executable crate (`gpterm` binary)
        ├── Cargo.toml
        ├── src/
        │   ├── lib.rs              # Reusable CLI runner & library entrypoints
        │   ├── main.rs             # Tokio runtime, tracing setup, CLI dispatch
        │   ├── cli.rs              # Clap command tree & Route mapping (deep-link + global flags)
        │   ├── runner.rs           # TUI vs --cli/--json/--format dispatch
        │   └── output/             # Stdout formatters (table, json, csv) for --cli mode
        └── tests/cli.rs            # CLI parsing, deep-link routing & stdout formatter integration tests
```

*(Planned Milestone 4 modules in `gpterm-core`: `live/` broadcast delay ring buffer, `replay/` JSONL recorder/player, `analysis/` lap/position charts, and `alerts/` live transition detector.)*

---

## 2. Dependency Boundaries (Strictly Enforced)

```text
gpterm (binary)
 ├── gpterm-tui
 │    └── gpterm-core
 │         └── gpterm-api
 └── gpterm-core
      └── gpterm-api
```

- **`gpterm-api`** knows nothing about domain caching, TUI, or CLI. It exposes the async `MotoGpClient` trait so `gpterm-core` is tested with deterministic in-memory fakes.
- **`gpterm-core`** has **zero** terminal/CLI/GUI/OpenSSL dependencies (verified via `cargo tree -p gpterm-core`). Any future frontend (Tauri, Iced, Dioxus, Flutter Rust Bridge, UniFFI iOS/Android) simply depends on `gpterm-core`.
- **`gpterm-tui`** renders `gpterm-core` domain state, manages terminal ergonomics (`FlagSafeBackend`, `HitMap`, `NavSnapshot`, `images.rs`), and delegates all API/cache/domain logic to `MotoGpService`.
- **`gpterm`** parses CLI flags (`clap`), maps subcommands to `gpterm_core::Route`, and launches `gpterm-tui` by default on a TTY or renders stdout (`--cli` / `--json` / `--format` / non-TTY).

---

## 3. Key Architectural Decisions Implemented

### Multi-Era Grand Prix Weekend Format Abstraction (ADR-0002)
- **`gpterm-api::SessionKind`**: Open, non-exhaustive enum (`FreePractice`, `Practice`, `Qualifying`, `SprintQualifying`, `Sprint`, `WarmUp`, `Race`, `SightingLap`, `Test`, `Other(String)`) preserving raw API codes verbatim.
- **`gpterm-core::domain::WeekendFormat`**: Dynamically inferred from actual sessions for `(event, category, season_year)` — handles pre-2013, 2013–2022, 2023–2026 Sprint Era v1 (`Top 10 → Q2`, unified grid), and 2027+ Sprint Era v2 (`Sprint Qualifying`, all-rider `Q1 Top 12 → Q2`, no MotoGP WarmUp, Sighting Laps).

### Pulselive API Resilience & Workarounds Built into `gpterm-core`
- **API v2 World Standings**: Uses `GET /motogp/v2/results/world-standings` (`type=rider|constructor|team`) natively (replacing retired `HTTP 410` v1 standings), with automatic fallback to rider aggregation for old historical seasons lacking native group rows.
- **Historical Per-Season Riders**: Because Pulselive's `GET /motogp/v1/riders?seasonYear=YYYY` ignores `seasonYear` and always returns the current active grid, `MotoGpService::riders()` reconstructs true per-season grids from `GET /motogp/v1/teams?categoryUuid=...&seasonYear=YYYY` (which embeds complete `BroadcastRiderDto` records with exact season teams, bikes, and colors), falling back to `/riders` only if `/teams` is empty.
- **Rider & Team Previous Championships**:
  - Riders use `GET /motogp/v1/riders/{legacyId}/statistics` across all GP classes (skipping zero-start reserve rows and bridging multi-year paddock gaps).
  - Teams bridge Broadcast `legacy_id` across seasons when preserved (e.g., `Trackhouse` ↔ `CryptoDATA RNF` on `legacy_id: 46`) and fall back to canonical MotoGP franchise matching (`Repsol Honda ↔ Honda HRC`, `VR46`, `Pramac`, `Gresini`, `Tech3`, `Trackhouse`).

### Rendering, Visuals & Mouse Architecture (`gpterm-tui`)
- **Pure Async Event Loop & Linear `FlagSafeBackend`**: `run_tui` multiplexes `crossterm::event::EventStream` (non-blocking burst drain), `mpsc` background responses, a 250ms tick interval, and OS termination signals (`Ctrl+C`, plus `SIGTERM`/`SIGHUP` on Unix/macOS/BSD) inside `tokio::select!`. Redraws run strictly on `needs_redraw` wrapped in DEC Mode 2026 atomic updates (`BeginSynchronizedUpdate`/`EndSynchronizedUpdate`), using a single linear $O(N)$ pass in `FlagSafeBackend::draw` to surgically wipe (`\x1b[2K`) only dirty rows containing Regional Indicator flag emojis while leaving native Kitty/Sixel/iTerm2 pixel overlays untouched.
- **Adaptive Bounded Visuals**: Uses native `ratatui-image` pixel protocols on Kitty/Sixel/iTerm2 (sizing circuit boxes dynamically via `StatefulProtocol::size_for`), zero-copy dual-color 2×4 Braille circuits and portraits on text-only terminals (cached in an 8-entry Braille frame cache), single-mode decoded image storage capped by a 24-entry LRU, fullscreen `z` zoom, and detached cross-platform `o` OS HD viewer launching via `open::that_detached` (native Win32 `ShellExecuteW` on Windows, zero Unix zombies).
- **Mouse, Cross-Links & Back History**: Render-time `HitMap` tracks exact clickable regions (tabs, sub-tabs, rows, circuit/photo controls, footer, and exact text-only `↗` `DetailLineLink` spans), hover highlights, OSC 22 `PointerShape`, double-click Calendar drill-down, contextual left/right wheel scrolling, and a `NavSnapshot` back stack (`Backspace` / `Alt+←` / right-click / contextual `⌫ Back` footer button). Native terminal selection uses `Shift + drag` + `Ctrl+Shift+C` (or `--no-mouse`).

---

## 4. Storage, Caching & Cross-Platform Paths

Using `directories::ProjectDirs::from("org", "gpterm", "gpterm")`:
- **Config** (`config_dir()`): `config.toml` (`locale`, `default_category`, `broadcast_delay_secs`, `live_poll_interval_ms`, `show_images`, `enable_colors`, `emoji_flags`).
- **Cache** (`cache_dir()`):
  - `http/` — JSON responses written atomically via unique PID+sequence temporary files (`atomic_write`) and keyed by endpoint + query hash, with TTL rules (no disk cache for live timing; lightweight 60s in-memory enrichment cache for live weather & broadcast schedules; short/medium TTL for current season; long TTL for completed historical seasons).
  - `assets/` — Downloaded official PNG/SVG/JPG images written atomically (including `touch_asset` after `304 Not Modified`), indexed by URL hash with ETag revalidation, plus materialized extension-preserving files for the `o` OS image viewer.
- **Data** (`data_local_dir()`):
  - `recordings/` — Planned for Milestone 4 live timing JSONL captures (`YYYY-MM-DD_<event>_<category>_<session>.jsonl`).

---

## 5. Implementation Milestones

- ✅ **Milestone 1 — Workspace & `gpterm-api`**: Cargo workspace setup, strict lints, `rustls` HTTP client, Results v1 + World Standings v2 + Broadcast (incl. `/riders/{legacyId}/statistics`) + Live Timing + Media endpoints, real JSON fixtures, `wiremock` tests.
- ✅ **Milestone 2 — `gpterm-core` & CLI `--cli` Mode**: Domain models, multi-era 2027+ formats, color/flag normalizers, Track Weather, disk cache, EN/FR i18n, Dev Mode `RequestTracer`, `clap` CLI + `table`/`json`/`csv` stdout formatters.
- ✅ **Milestone 3 — `gpterm-tui` Core, Deep-Linking & Interactive Polish**: Transparent-bg 24-bit theme, `FlagSafeBackend`, HD + 2×4 Braille visuals + `z` zoom + `o` OS viewer, Live Timing (standby polling, Next Event countdown, dual 24h local/track times, grouped DNF/NC/DNS/DSQ), Standings v2, Calendar/Event/Session, historical Riders/Teams + Previous Championships, `btop`-style mouse + exact `↗` cross-links + Back history, contextual info banners, Dev Mode drawer.
- 🚧 **Milestone 4 — Live Delay Sync, Replay, Charts & Alerts**: Broadcast Delay ring buffer, JSONL session recorder & offline replay player, terminal analysis charts (lap gaps, position progression, rider comparisons), configurable alerts/notifications, and cross-platform CI matrix (Linux/Windows/macOS/FreeBSD).

---

## 6. Planned Milestone 4 Architecture — UI-Agnostic `LiveEngine` in `gpterm-core`

During `v0.1.0`, live timing polling orchestration, category reconciliation, and navigation history remain inside `gpterm-tui/src/app.rs` while `gpterm-core` owns pure domain transitions (`LiveTimingSnapshot::should_poll_live_at()`, `MotoGpService`, `DiskCache`, `Route`, `Action`, `AppEvent`).

At the start of **Milestone 4** — before implementing Broadcast Delay, JSONL replay, live alerts, or any future GUI/mobile frontend (Tauri / Iced / mobile) — extract a dedicated **`LiveEngine`** module inside `crates/gpterm-core/src/live/`:

- **Decoupled Adaptive Polling Loop**: Separates fast Timing Gateway polling (`livetiming-lite` every 3s during `Live`/`RedFlag`/`Interrupted`/`Delayed` or active `[start - 2m, end + 15m]` windows) from slow auxiliary enrichment (weather & broadcast schedules refreshed at most every 60s).
- **Anti-Spoiler Broadcast Delay Ring Buffer**: Buffers incoming `LiveTimingSnapshot` frames by timestamp and releases them at `now - broadcast_delay_secs` (`+`/`-` adjustable at runtime).
- **JSONL Session Recorder & Offline Replayer**: Streams timestamped live snapshots to `data_local_dir()/recordings/` and plays them back through the exact same `LiveEngine` channel interface (`gpterm replay <file.jsonl>`).
- **Live Transition & Alert Detector**: Emits typed domain alerts (e.g., `Live → RedFlag`, leader change, new fastest lap) over a unified async stream (`watch::Receiver<LiveEngineState>` + `mpsc::Receiver<AppEvent>`) consumed identically by `gpterm-tui` and future graphical frontends.
- **Bounded Concurrency & Cancellation**: Replaces ad-hoc spawned tasks with structured cancellation (`CancellationToken` / `JoinHandle::abort`) and a `Semaphore` bounding concurrent asset/history requests.
