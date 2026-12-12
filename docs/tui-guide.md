# GPterm Interactive TUI Guide

GPterm ships a fast, keyboard-first **Ratatui** Terminal User Interface (`gpterm-tui`) backed by the UI-agnostic `gpterm-core` engine.

---

## Launching & CLI Deep-Linking

When invoked on an interactive terminal (TTY) without `--cli`, `--json`, or `--format`, every command opens the interactive TUI directly on the matching screen:

```bash
# Default dashboard (Live Timing Tower)
gpterm

# Deep-link directly into Standings (BMW M Award, 2025)
gpterm standings bmw --season 2025

# Deep-link into the latest/live Grand Prix weekend (or a specific GP)
gpterm event
gpterm event THA --season 2025

# Deep-link directly into a session classification (FP1, PR, SQ, Q1, Q2, SPR, RAC...)
gpterm session RAC --event THA --season 2025

# Deep-link into Riders or Teams rosters
gpterm riders --season 2025 --category motogp
gpterm teams --season 2025 --category motogp
```

Pass `--cli`, `--json`, or `--format table|json|csv` (or pipe stdout to another process) to bypass the TUI and emit structured output directly to stdout. See [CLI Reference](cli-reference.md) for all scripting flags.

---

## Tabs & Views

| Key | Tab | Highlights |
| :--- | :--- | :--- |
| `1` | **Live** | Locked to the active/latest session (`LIVE`/`FINISHED`/`RED FLAG`/`INTERRUPTED`/`DELAYED`/`PIT`/`NC`), smart standby polling (stays active across `LIVE`, `RED FLAG`, `INTERRUPTED`, `DELAYED`, and delayed starts within `[start - 2 min, end + 15 min]` until confirmed finished; red `Space Manual` indicator when paused), **Next Session / Next Event** banner & live countdown across all categories, enriched **Track Weather**, session metadata & rider telemetry (`Bike`, `Best (Lap X/Y)`, `Gap leader + prev`, `Track: In Pit / On Track`), and official circuit map |
| `2` | **Standings** | Powered natively by MotoGP's **API v2 World Standings** with sub-tabs (`←`/`→` or `h`/`l`): **Riders**, **BMW M Award**, **Teams**, and **Constructors** (with official color swatches and graceful fallback for historical seasons) |
| `3` | **Calendar** | Season calendar (`t` toggles official tests) → `Enter` into **Grand Prix Weekend** (auto-detected multi-era format incl. 2027+, sessions, starting grid, circuit map, **Track Weather**) → `Enter` into **Session Classification** (qualifying cutoffs like `Top 10 → Q2` / `Top 12 → Q2`, `AVG KM/H` vs `TOP KM/H`, normalized `DNF` status, **Track Weather**) |
| `4` | **Riders** | Official riders roster with nationalities, racing number badges, official hex colors, portrait panel, clickable Team link (`↗`), and **Previous Championships** history across all GP classes (handling rookies & multi-year paddock gaps) |
| `5` | **Teams** | Official teams roster with hex color swatches, constructor tags, clickable rider lineup (`↗`), team banner panel, and clickable **Previous Championships** history |

---

## Keyboard & Mouse Controls (`btop` / `htop`-style)

Mouse click and scroll capture is **enabled by default** (hold **`Shift + drag`** for native terminal text selection and copy-paste, or launch with **`--no-mouse`** to disable mouse capture completely).

### Mouse Interactions
- **Hover feedback (`btop`-style + OSC 22)**: Hovering over tabs, sub-tabs, table rows, `(z)`/`(o)` controls, or footer buttons highlights them immediately (subtle slate tint on table rows distinct from the active selection); on terminals supporting OSC 22 (**Kitty**, **Ghostty**, **Foot**, **XTerm**), the OS pointer switches dynamically between a **hand (`pointer`)** over clickable zones and the standard **arrow (`default`)** elsewhere (automatically reset on exit).
- **Left-click** top-level tabs (`1 Live` – `5 Teams`), Standings sub-tabs (`Riders`, `BMW M Award`, `Teams`, `Constructors`), table rows, circuit/photo previews (or `(z)` / `(o)`), any underlined **`↗` cross-view link** inside **`Details & Visuals`** (clickable strictly on the link text itself: Event → Calendar, Rider → Riders, Team → Teams, Team roster → Riders, or a **Previous Championship** row → Standings for that exact season & category), and any action in the bottom footer bar (including the contextual **`⌫ Back`** button).
- **Native text selection & copy**: Hold **`Shift + drag`** to select text natively in your terminal and press **`Ctrl+Shift+C`** to copy (or launch with **`--no-mouse`** to disable mouse capture completely).
- **Double-click** a Grand Prix in Calendar or a Session in Event Detail to open it (`Enter`).
- **Mouse wheel** over the left table moves selection up/down; wheel over the right **`Details & Visuals`** panel scrolls the detail view.
- **Right-click** navigates back through cross-view navigation history (or up one level in Calendar drill-downs) or closes open popups (`?` Help / `z` Zoom); clicking outside a popup also closes it.

### Keyboard Shortcuts

| Key(s) | Action |
| :--- | :--- |
| `1` – `5` | Jump directly to Live, Standings, Calendar, Riders, or Teams |
| `Tab` / `Shift+Tab` | Cycle next / previous top-level tab |
| `↑` / `↓` or `k` / `j` | Move selection cursor up / down |
| `g` / `G` (`Home` / `End`) | Jump to first / last row |
| `PgUp` / `PgDn` or `K` / `J` (`Shift+↑`/`↓`) | Scroll the `Details & Visuals` side panel up / down (scrollbar appears automatically when content overflows) |
| `←` / `→` or `h` / `l` | Switch Standings sub-tabs (`Riders`, `BMW M Award`, `Teams`, `Constructors`) |
| `Enter` | Drill down (`Calendar` → `Grand Prix Weekend` → `Session Classification`) |
| `Esc` | Close active popup or navigate up one level (`Session` → `Event` → `Calendar`) |
| `Backspace` / `Alt+←` | Go back to the previous view in cross-view navigation history (falls back to Calendar drill-back when history is empty) |
| `[` | Switch to previous (older) season *(Standings, Calendar, Riders, Teams)* |
| `]` | Switch to next (newer) season *(Standings, Calendar, Riders, Teams)* |
| `c` | Cycle championship category *(Standings, Event, Session, Riders, Teams — auto-reconciles onto the available class when stepping into a single-category season such as `2027`)* |
| `t` | Toggle official pre-season / post-season tests on Calendar |
| `r` | Force an immediate one-shot refresh bypassing disk cache *(also retries failed visuals & history; honors `--offline`)* |
| `Space` | Toggle Live Timing smart auto-refresh between `Space Auto` and red `Space Manual` *(Live tab only)* |
| `z` | Zoom circuit map, rider portrait, or team photo fullscreen *(Live, Event, Session, Riders & Teams views)* |
| `o` | Open the official HD rider photo, team photo, or circuit map in your OS default image viewer *(native detached viewer on Linux/BSD, macOS, and Windows `ShellExecuteW`)* |
| `D` | Toggle Developer Mode drawer showing live API & disk-cache requests plus the detected terminal graphics protocol (`--dev` enables on startup) |
| `Ctrl+L` | Force a full synchronized screen redraw |
| `L` | Switch interface language live between **English (`en`)** and **French (`fr`)** |
| `?` | Toggle the centered keyboard shortcuts help overlay |
| `q` / `Ctrl+C` | Quit GPterm and restore the terminal cleanly *(also handles `SIGTERM` / `SIGHUP` gracefully on Unix/macOS/BSD)* |

---

## Track Weather (`Météo Piste`)

Whenever the MotoGP Pulselive API provides session weather conditions (`track`, `weather`, `air_temp`, `ground_temp`, `humidity`), GPterm displays:

- A **compact weather summary** per session on the Grand Prix Weekend screen and directly in the Session Classification banner (e.g., `⛅ Partly-Cloudy • Dry • Air 36°C • Track 50°C • 41%`).
- A **structured Track Weather card** in the right-hand Details & Visuals panel (shown automatically when terminal width ≥ 110 columns), highlighting `Wet` track conditions in amber.

---

## Official Visual Identity, Colors & Terminal Images

- **Transparent Terminal Background**: GPterm renders with `Color::Reset` backgrounds so your terminal's native theme and transparency are preserved.
- **Official 24-bit TrueColor**: Team and rider badges use the exact hex colors published by MotoGP, automatically detecting 24-bit terminals (including Windows Terminal via `WT_SESSION`, `foot`, `rio`, Kitty, Ghostty, WezTerm, Alacritty, and `COLORTERM=truecolor`), cleanly falling back to xterm 256-color palettes when TrueColor is unavailable (such as macOS `Terminal.app`), or monochrome when `--no-color` or `NO_COLOR` is set.
- **Native HD Terminal Photos + 2×4 Braille Fallback + OS Viewer (`o`)**: Official circuit maps (`info.svg` preferred over `simple.png`), rider portraits (`.png`/`.jpg`), and team banners are downloaded through the ETag-backed disk cache (`cache_dir/assets/`) and kept in a bounded in-memory LRU cache (`<= 24` decoded visuals with cached Braille frames for zero-overhead idle redraws). On graphics-capable terminals (**Rio Terminal** — tested — as well as **Kitty**, **Ghostty**, **WezTerm**, **Foot**, and **iTerm2**), GPterm automatically detects the native pixel protocol (`Kitty`, `Sixel`, or `iTerm2`) and renders crisp, full-resolution inline photos and circuit maps directly in the terminal. On text-only terminals without a pixel protocol (such as COSMIC Terminal, GNOME Terminal, or Alacritty), circuit maps render in **2×4 colored Unicode Braille** (with marker legend `■ FL/I1-I3`, `■ Speed Trap`) and **Riders** / **Teams** photos render in **dual-color 2×4 Unicode Braille** (with transparent cutout silhouettes and automatic head-and-shoulders framing on Riders), all expandable fullscreen with **`z`**. On **all** terminals, pressing **`o`** opens the locally cached HD photo or circuit map directly in your native OS image viewer (detached `xdg-open`/`gio`/`wslview` on Linux/BSD, `open` on macOS, native Win32 `ShellExecuteW` on Windows). Press **`D`** to inspect the detected graphics protocol in Developer Mode. Passing `--no-images` replaces inline photos with clean official-color profile cards while keeping `o` available.
- Pass `--no-images` (or set `show_images = false` in `config.toml`) to disable image rendering cleanly.
- Pass `--ascii-flags` (or set `emoji_flags = false` in `config.toml`) if your terminal font does not include Unicode flag emojis and you prefer fixed-width `[ES]` / `[FR]` ISO codes.
