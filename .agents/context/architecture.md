# GPterm — Architecture Blueprint

This document defines the modular Rust workspace architecture designed to power the TUI + CLI today and graphical applications (desktop, tablet, mobile) tomorrow.

---

## 1. Cargo Workspace Layout (Stage 2 Target)

```text
GPterm/
├── Cargo.toml                      # Workspace root, shared dependencies & [workspace.lints]
├── Cargo.lock                      # Tracked (binary application)
├── rustfmt.toml                    # Consistent formatting rules (Edition 2024)
├── AGENTS.md                       # Master agent governance
├── CLAUDE.md                       # Pointer to AGENTS.md
├── .cursor/rules/gpterm.mdc        # Pointer to AGENTS.md
├── .agents/                        # Rules, context, skills, modification journal
├── docs/                           # User guides, ADRs, API docs
└── crates/
    ├── gpterm-api/                 # HTTP client, MotoGP Pulselive DTOs, fixtures, wiremock tests
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── client.rs           # Async reqwest (rustls) client, retries, ETag, User-Agent
    │   │   ├── error.rs            # ApiError (thiserror)
    │   │   ├── endpoints/          # results.rs, broadcast.rs, live_timing.rs, media.rs
    │   │   └── models/             # Defensive serde DTOs per API family
    │   └── tests/
    │       ├── fixtures/           # Recorded/sanitized real MotoGP API JSON payloads
    │       └── ...                 # wiremock unit tests + #[ignore] live smoke tests
    │
    ├── gpterm-core/                # Pure domain & UI-agnostic engine (ZERO TUI/CLI deps)
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── domain/             # Strongly typed entities (Season, Event, Session, Rider, Color, etc.)
    │   │   ├── live/               # Live timing poller, state differ, Broadcast Delay ring buffer
    │   │   ├── replay/             # JSONL session recorder & time-indexed replay player
    │   │   ├── cache/              # OS-standard disk cache (data + media assets + TTL/offline)
    │   │   ├── alerts/             # Event detector (red flag, crash, fastest lap, session start)
    │   │   ├── analysis/           # Lap gap series, position history, rider comparison datasets
    │   │   ├── assets/             # Official hex color parser/normalizer, ISO country -> flag mapping
    │   │   ├── config/             # config.toml schema & cross-platform ProjectDirs loader
    │   │   ├── i18n/               # Translation catalog (en, fr) and Locale enum
    │   │   ├── app/                # UI-agnostic state machine (Route, Action, AppState, AppEvent)
    │   │   └── error.rs            # CoreError (thiserror)
    │   └── tests/
    │
    ├── gpterm-tui/                 # Terminal UI frontend (Ratatui + Crossterm + ratatui-image)
    │   ├── Cargo.toml
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── terminal.rs         # Raw mode, alternate screen, panic hook restoration
    │   │   ├── theme.rs            # Official MotoGP 24-bit TrueColor -> 256c fallback styling
    │   │   ├── images.rs           # ratatui-image adapter + Kitty/Sixel/iTerm2/Halfblocks + fallback
    │   │   ├── input.rs            # Keybinding mapper -> gpterm_core::app::Action
    │   │   ├── views/              # dashboard.rs, live.rs, standings.rs, calendar.rs, analysis.rs, replay.rs
    │   │   └── widgets/            # timing_tower.rs, flag_badge.rs, lap_chart.rs, alert_bar.rs
    │   └── tests/                  # Ratatui TestBackend render & snapshot tests
    │
    └── gpterm/                     # Main executable crate (`gpterm` binary)
        ├── Cargo.toml
        ├── src/
        │   ├── main.rs             # Tokio runtime, tracing setup, CLI dispatch
        │   ├── cli.rs              # Clap command tree & Route mapping (deep-link)
        │   └── output/             # Stdout formatters (table, json, csv) for --cli mode
        └── tests/                  # CLI argument parsing & stdout output integration tests
```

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

- **`gpterm-api`** knows nothing about domain caching, TUI, or CLI. It exposes an async trait (e.g., `MotoGpApiClient`) so `gpterm-core` can be tested with in-memory mocks.
- **`gpterm-core`** has **zero** terminal/CLI/GUI dependencies. Any future frontend (Tauri, Iced, Dioxus, Flutter Rust Bridge, UniFFI iOS/Android) simply depends on `gpterm-core` and drives `AppState` via `Action`s and `Route`s.
- **`gpterm-tui`** renders `gpterm-core` state and translates key/mouse events into `gpterm_core::app::Action`. Business logic does **not** live in TUI widgets.
- **`gpterm`** parses CLI flags (`clap`), maps subcommands to a `gpterm_core::app::Route`, and decides whether to launch `gpterm-tui` (default) or render stdout (`--cli` / `--json` / `--format` / non-TTY).

---

## 3. UI-Agnostic Application State Machine (TEA / Elm-Inspired)

To keep TUI and future GUIs synchronized without duplicating logic, `gpterm-core::app` models navigation and interaction cleanly:

- **`Route`**: Represents every deep-linkable screen:
  - `Route::Dashboard`
  - `Route::LiveTiming { category: Option<CategorySlug> }`
  - `Route::Standings { kind: StandingsKind, season: Option<SeasonYear>, category: Option<CategorySlug> }` (where `StandingsKind` includes `Riders`, `Constructors`, `Teams`, `BmwAward`, `Independent`, `Rookie`)
  - `Route::Calendar { season: Option<SeasonYear> }`
  - `Route::EventDetail { season: SeasonYear, event_id: EventUuid }`
  - `Route::SessionDetail { session_id: SessionUuid }`
  - `Route::RiderProfile { rider_id: RiderId }`
  - `Route::Replay { path: PathBuf }`
- **`Action`**: User intents (`Navigate(Route)`, `SelectCategory(...)`, `AdjustBroadcastDelay(i32)`, `ToggleReplayPause`, `SetReplaySpeed(f32)`, `Refresh`, `SetLocale(Locale)`, etc.).
- **`AppEvent`**: Async background notifications (`LiveSnapshotReceived`, `StandingsLoaded`, `AssetCached`, `AlertTriggered`, `ErrorOccurred`).

### Multi-Era Grand Prix Weekend Format Abstraction (ADR-0002)
To support historical formats (pre-2023), Sprint Era v1 (2023–2026), Sprint Era v2 (2027+ split Sprint/GP grids & no MotoGP WarmUp), and unknown future formats without breaking changes:
- **`gpterm-api::SessionKind`**: An open, non-exhaustive classification enum (`FreePractice`, `Practice`, `Qualifying`, `SprintQualifying`, `Sprint`, `WarmUp`, `Race`, `SightingLap`, `Test`, `Other(String)`) that always preserves the raw API session code and description alongside the normalized kind.
- **`gpterm-core::domain::WeekendFormat`**: Resolved dynamically from the actual sessions returned for an `(event, category, season_year)` tuple rather than hardcoded assumptions. Exposes optional era metadata (`QualifyingCutoff` such as top 10 in `PR` / top 2 in `Q1` for 2023–2026 vs top 12 in all-rider `Q1` for 2027+, and `GridTarget` distinguishing `UnifiedSprintAndGrandPrix`, `SprintOnly`, and `GrandPrixOnly`). UI views always render every session returned by the API even when no era rule matches.

---

## 4. Storage, Caching & Cross-Platform Paths

Using `directories::ProjectDirs::from("org", "gpterm", "gpterm")`:
- **Config** (`config_dir()`): `config.toml` (default category, locale `en`/`fr`, polling interval, default broadcast delay, alert rules, image rendering preference).
- **Cache** (`cache_dir()`):
  - `http/` — JSON responses keyed by endpoint + query hash, with TTL rules (short/no cache for live timing, medium TTL for current season, long/permanent cache for completed past seasons).
  - `assets/` — Downloaded official PNG/SVG/JPG images (flags, circuit layouts, rider photos) indexed by URL hash.
- **Data** (`data_local_dir()`):
  - `recordings/` — Live timing JSONL captures (`YYYY-MM-DD_<event>_<category>_<session>.jsonl`) for offline replay.

---

## 5. Planned Implementation Milestones (Stage 2+)

Each milestone will be planned, implemented on working branches from `develop`, unit-tested, journaled, and merged into `develop`:

- **Milestone 1 — Workspace & `gpterm-api`**: Cargo workspace setup, lints, `rustls` HTTP client, core Results/Broadcast/Live Timing endpoints (including BMW Award), JSON fixtures, `wiremock` tests.
- **Milestone 2 — `gpterm-core` & CLI `--cli` Mode**: Domain models, color/flag normalizers, disk cache, i18n (`en`/`fr`), `clap` CLI + `table`/`json`/`csv` stdout formatters.
- **Milestone 3 — `gpterm-tui` Core & Deep-Linking**: Ratatui shell, official 24-bit MotoGP theme + 256c fallback, adaptive `ratatui-image` rendering + `--no-images`, Dashboard, Calendar, Standings (including BMW Award), Session Classification, default deep-link routing from CLI.
- **Milestone 4 — Live Timing, Delay Sync & Replay**: Real-time polling engine, Live Timing Tower with official sector/status colors, Broadcast Delay buffer, JSONL recorder & replay player.
- **Milestone 5 — Analysis Charts, Alerts & Polish**: Terminal charts (lap gaps, position progression, rider comparison), configurable alerts/notifications, cross-platform CI matrix (Linux/Windows/macOS/FreeBSD), comprehensive user documentation.
