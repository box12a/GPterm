# GPterm — Product Specification

> Living product specification defining GPterm's functional scope, user experience, visual direction, and motorsport features.

---

## 1. Vision

**GPterm** brings the full MotoGP paddock experience into the terminal—and eventually to desktop, tablet, and mobile graphical frontends—by combining **Live Timing**, **Results API**, **Broadcast API**, and **official MotoGP visual assets** in a clean, ultra-responsive Rust application.

Inspiration projects (adapted natively to MotoGP's API and culture):
- `JustAman62/undercut-f1` — Live timing TUI ergonomics, broadcast delay sync, local recording & replay.
- `IAmTomShaw/f1-race-replay` — Race progression storytelling and replay UX.
- `br-g/openf1` — Clean telemetry/session data modeling and structured querying.
- `iDharshan/f1-terminal` — Compact terminal motorsport visualizations and circuit views.

---

## 2. Championship & Session Coverage

### Categories
- Discover and support **all championship categories dynamically exposed by the API** (do not hardcode a fixed list).
- Default selection: **MotoGP** (premier class), with seamless switching to **Moto2**, **Moto3**, **MotoE**, Red Bull Rookies, Talent Cups, and any historical or special category returned by the API.

### Session Types
Support every session type returned by the API without hardcoding a closed list, including:
- Free Practice (`FP1`, `FP2`, `FP3`, `FP4` in historical seasons)
- Practice (`PR`)
- Qualifying (`Q1`, `Q2`, combined qualifying, legacy single `QP`)
- **Sprint Qualifying** (`SQ` / `SPQ` — introduced in the 2027 weekend format to set the Sprint grid separately)
- Sprint Race (`SPR`)
- WarmUp (`WUP` — historical & 2023–2026 seasons; removed for MotoGP in 2027+)
- Pit Lane Sighting Laps (2027+ Sunday pre-GP shakedown window)
- Grand Prix Race (`RAC`, plus multi-race classes such as MotoE `RAC1`/`RAC2`)
- Pre-Season & Post-Season Official Tests (`TEST`, day-by-day test sessions)
- Any unknown or future session shortname (preserved verbatim so future regulation changes never break the app).

### Grand Prix Weekend Formats (Historical, Current & 2027+)
GPterm must natively adapt its weekend schedules, qualifying cutoff lines, and starting grid displays across all eras:
- **Historical Pre-2013 & 2013–2022**: Single qualifying (pre-2013) or `FP1–FP3` (combined top 10 -> `Q2`), `FP4`, `Q1` (top 2 -> `Q2`), `Q2`, `WUP`, `RAC` (no Sprint).
- **Sprint Era v1 (2023–2026)**: Friday `FP1` + `PR` (top 10 -> `Q2`); Saturday `FP2`, `Q1` (top 2 -> `Q2`), `Q2` (**unified grid** for both Sprint and Grand Prix), `SPR`; Sunday `WUP` + `RAC`.
- **Sprint Era v2 (2027+ / 850cc Regulations)**:
  - **Friday**: `FP1` (45 min), `FP2` (30 min, non-qualifying), and dedicated **Sprint Qualifying** (15 min, all riders -> **sets Saturday's Tissot Sprint grid only**).
  - **Saturday**: `FP3` (20 min), **GP Qualifying** (`Q1` 15 min with **all riders**, top 12 advance -> `Q2` 15 min -> **sets Sunday's Grand Prix grid only**), and the **Tissot Sprint**.
  - **Sunday**: Support races (`Moto3`, `Moto2`), **no MotoGP WarmUp** (replaced by 10-minute Pit Lane Sighting Laps), followed by the **MotoGP Grand Prix**.
- **Other Classes & Future Changes**: Moto2/Moto3 (no Sprint), MotoE (double races), Pre/Post-Season Tests, and any post-2027 format changes handled dynamically from API session lists.

### Data Domains Beyond Live Timing
1. **Seasons & Calendars**: Browse any historical or current season calendar, Grand Prix weekends, session schedules (local track time + user local timezone), circuit details, and weather/track metadata.
2. **Standings**:
   - Riders World Championship *(v2 `/motogp/v2/results/world-standings`)*
   - Constructors Championship *(v2 native with historical fallback)*
   - Teams Championship *(v2 native with historical fallback)*
   - Independent Riders / Teams & Rookies standings (when exposed)
   - **BMW M Award** (Qualifying Standings: `/results/standings/bmwaward?seasonUuid={seasonId}`)
3. **Session Results & Analysis**:
   - Full session classifications (position, rider number, name, team, bike/constructor, best lap, gap to first/prev, laps completed, top speed, status `CL`/`DNF`/`DNS`/`DSQ`/`NC`, points).
   - Detailed lap-by-lap analysis, sector times, and links/references to official PDF/timing documents when exposed by the API.
4. **Riders, Teams & Circuits (Broadcast API)**:
   - Historical per-season rider rosters (built from Broadcast `/teams?categoryUuid=...&seasonYear=...` since `/riders` ignores `seasonYear`) with number, nationality, team, manufacturer, official colors, portrait asset, and **Previous Championships** history across all GP classes via `/riders/{legacyId}/statistics` (handling Moto2/Moto3 rookies and multi-year paddock gaps).
   - Team rosters with official colors, clickable rider lineups, and **Previous Championships** history (bridging Broadcast `legacy_id` + canonical MotoGP franchise matching across sponsor changes).
   - Circuit information (country flag, length, corners, track layout SVG/PNG asset, `z` fullscreen zoom with specs & sector legend).
   - Cross-view clickable `↗` links inside `Details & Visuals` backed by multi-step Back navigation history (`Backspace`, `Alt+←`, right-click, `⌫ Back`).

---

## 3. CLI & TUI Interaction Contract

GPterm ships a single binary (`gpterm`) supporting both interactive TUI exploration and scriptable CLI usage:

1. **Default launch (`gpterm`)**:
   - Opens the interactive TUI on the **Live** tab.
   - Displays the active live session (when running, paused, delayed, or under red flag), or the latest finished session alongside the **Next Session / Next Event** banner and live countdown across all categories.
2. **Subcommands Deep-Link into TUI by Default**:
   - Every API-backed data view is reachable via a clean CLI subcommand, e.g.:
     - `gpterm live [--category motogp]`
     - `gpterm standings riders [--season 2025] [--category motogp]`
     - `gpterm standings constructors [--season 2025]`
     - `gpterm standings teams [--season 2025]`
     - `gpterm standings bmw [--season 2025]`
     - `gpterm calendar [--season 2025]`
     - `gpterm event <event-slug-or-round> [--season 2025]`
     - `gpterm session <session-id-or-short> [--event ...] [--season 2025]`
     - `gpterm riders [--season 2025] [--category motogp]`
     - `gpterm teams [--season 2025] [--category motogp]`
     - `gpterm replay <recording.jsonl>` *(Milestone 4)*
   - **By default, running any subcommand launches the TUI directly on that exact screen** (pre-loaded with the requested season/category/view).
3. **Direct Stdout Mode (`--cli`, `--json`, `--format`)**:
   - Passing `--cli` prints a styled terminal table directly to stdout and exits (no TUI alternate screen).
   - Passing `--json` (shorthand for `--cli --format json`) or `--format table|json|csv` outputs machine-readable or formatted data directly to stdout.
   - When stdout is **not a TTY** (e.g., piped into `jq` or redirected to a file), automatically behave cleanly as `--cli` (defaulting to structured output without corrupting streams with TUI escape codes).

---

## 4. Visual Direction & Official MotoGP Assets

GPterm must feel unmistakably like an official MotoGP timing screen:
- **Official Colors First**:
  - Always use the official hex color codes provided by the API for teams, manufacturers, riders, and badges (e.g., Ducati red, Pramac purple, VR46 neon yellow, Gresini pale blue, KTM orange, Aprilia black/red, Yamaha blue, Honda HRC).
  - Preserve official timing semantics: **Red** (overall fastest / all-time best), **Orange** (personal best), **Grey/White** (no improvement), **Yellow/Red/Green/Checkered** track flag states, **PIT** badges.
  - Render in **24-bit TrueColor** with automatic contrast checking and graceful degradation to **256-color / ANSI** terminals.
- **Official Media & Image Assets (Adaptive Hybrid Rendering)**:
  - Download and locally cache official API assets (country flags, circuit maps, rider portraits, manufacturer/team visuals).
  - Render real images in the TUI using `ratatui-image` with automatic terminal protocol detection (**Kitty, Sixel, iTerm2, Halfblocks**).
  - Always provide crisp, legible fallbacks (Unicode country flag emojis + ISO country codes, styled text badges, Braille/Canvas track/chart views) on basic terminals, Windows consoles, BSD consoles, or SSH sessions.
  - Provide a global `--no-images` flag and `config.toml` toggle.

---

## 5. Motorsport Power Features (Roadmap)

All five capabilities below are first-class architectural requirements:

1. **Broadcast Delay Sync (Anti-Spoiler Buffer)**:
   - Buffer incoming live timing snapshots in `gpterm-core` with a configurable delay (`0s` to `180s+`, quick `+1s / -1s / +5s / -5s` hotkeys) so the terminal matches TV/streaming broadcast lag.
2. **Live Session Recording & Local Replay**:
   - Record live timing feeds to timestamped JSONL files in the user's OS data directory.
   - Replay recorded sessions offline inside the TUI with play/pause, speed controls (`0.5x`, `1x`, `2x`, `4x`, `8x`), and timeline scrubbing/seek—also invaluable for developing and testing live screens outside race weekends.
3. **Smart Disk Cache & Offline Browsing**:
   - Cache immutable historical seasons, classifications, standings, and downloaded media assets locally with smart TTL / ETag revalidation.
   - Allow browsing previously cached seasons and replays cleanly when offline.
4. **Terminal Charts & Session Analysis**:
   - Native Ratatui charts/sparklines/canvas views for:
     - Position progression over race laps
     - Gap-to-leader evolution per lap
     - Head-to-head rider lap time comparison
     - Sector splits & top-speed comparisons
5. **Configurable Alerts & Notifications**:
   - Detect live state transitions in `gpterm-core` (Red Flag, Yellow Flag, rider Crash/DNF, Session Start/Finish, new Overall Fastest Lap, Favorite Rider updates).
   - Surface alerts in the TUI notification bar, optional terminal bell, and optional native desktop notifications (behind a feature flag/config toggle).

---

## 6. Internationalization (i18n)

- **English (`en`)** is the default UI language.
- **French (`fr`)** is supported from day one.
- All user-visible strings (headers, labels, status messages, help overlays, CLI descriptions where applicable) are keyed in `gpterm-core::i18n` so future languages can be added without modifying TUI/GUI logic.
