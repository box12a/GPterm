<div align="center">

# 🏍️ GPterm

**Follow MotoGP™ live timing, world standings, multi-era calendars, riders, and teams — directly from your terminal.**

*Fast, cross-platform Rust TUI & scriptable CLI with official 24-bit MotoGP colors, HD inline circuit maps & portraits, Track Weather, clickable cross-view navigation, and offline disk caching.*

[![Rust 1.85+](https://img.shields.io/badge/Rust-1.85%2B%20(Edition%202024)-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Linux%20%7C%20macOS%20%7C%20Windows%20%7C%20BSD-blue)](#quick-start)
[![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-green)](#license)
[![MotoGP API](https://img.shields.io/badge/MotoGP%20API-v1%20%26%20v2-e10600)](https://github.com/box12a/motogp-api-docs)

[Features](#features) • [Screenshots](#screenshots) • [Quick Start](#quick-start) • [Recommended Terminals](#recommended-terminals) • [Documentation](#documentation) • [Roadmap](#roadmap)

<p align="center">
  <img src="docs/screenshots/gpterm.png" alt="GPterm fullscreen Live Timing Tower, Track Weather, HD Circuit Map, and Next Event countdown" width="960" />
</p>

</div>

---

## Features

Everything below is **implemented, tested, and ready to use today**:

### 🏁 Live Timing Tower & Smart Standby
- **Real-time session tracking** across all active classes (`MotoGP™`, `Moto2™`, `Moto3™`, `MotoE™`, official tests) with highlighted session states (`LIVE`, `FINISHED`, `RED FLAG`, `INTERRUPTED`, `DELAYED`), `PIT` badges, clean grouping for non-classified riders (`DNF`, `NC`, `DNS`, `DSQ`), and enriched `Details & Visuals` telemetry (session date/distance, rider bike, best lap number `Lap X/Y`, leader & previous gaps, live Pit/Track status).
- **Smart auto-refresh**: stays active during `LIVE`, `RED FLAG`, `INTERRUPTED`, and `DELAYED` sessions — as well as across `[start - 2 min, end + 15 min]` wake-up windows for delayed starts — and automatically drops to standby once the session is confirmed finished (with a `Space` toggle that highlights `Space Manual` in red when paused).
- **Next Session & Next Event banner + countdown**: automatically discovers the next upcoming session across **all** categories (or the next Grand Prix / Test event with country flag, circuit, participating categories, and dual 24h **client + track local time**).

### 🏆 World Standings (API v2 Native)
- Powered by MotoGP's **v2 World Standings API** (`/motogp/v2/results/world-standings`) with instant sub-tabs: **Riders**, **BMW M Award** (Qualifying), **Teams**, and **Constructors** (with graceful fallback for historical seasons).
- Browse across seasons (`[` / `]`) and dynamically discovered championship categories (`c`), with contextual footer hints that automatically hide unavailable controls (e.g., single-category 2027).

### 📅 Multi-Era Season Calendar, Weekends & Classifications
- Full season calendars with optional pre/post-season official tests (`t`), drilling cleanly from **Calendar → Grand Prix Weekend → Session Classification**.
- **Multi-era weekend intelligence**: automatically adapts to pre-2013, 2013–2022, 2023–2026 Sprint Era v1 (`Top 10 → Q2`, unified grid), and **2027+ Sprint Era v2** (separate `Sprint Qualifying`, all-rider `Q1 Top 12 → Q2`, no MotoGP WarmUp, Pit Lane Sighting Laps).
- **Track Weather (`Météo Piste`)** cards (sky, Dry/Wet track surface, air & asphalt temperatures, humidity) and contextual Race/Sprint **Starting Grid** previews.

### 🧑‍🚀 Historical Riders & Teams Rosters + Previous Championships
- True **per-season historical grids** (reconstructed from Broadcast `/teams` so past seasons show that exact year's lineup, team, bike, and official colors).
- **Previous Championships history** in `Details & Visuals`:
  - **Riders**: shows the last 3 GP seasons actually raced across **all** categories via `/riders/{legacyId}/statistics` — seamlessly handling Moto2/Moto3 rookies and multi-year paddock gaps.
  - **Teams**: shows the last 3 prior seasons via Broadcast `legacy_id` bridging and sponsor-resilient franchise matching (`Repsol Honda ↔ Honda HRC`, `VR46`, `Pramac`, `Gresini`, `Tech3`, `Trackhouse`).
  - Clicking any past season row jumps straight into **Standings** for that exact year and category.

### 🎨 Official Visual Identity, HD Images & Mouse Ergonomics
- **Official 24-bit TrueColor** team & rider badges (with 256-color and `--no-color` fallbacks) on a transparent terminal background (`Color::Reset`).
- **Adaptive graphics**: native HD inline circuit maps, rider portraits, and team photos on **Kitty / Sixel / iTerm2** terminals, with high-resolution **2×4 Unicode Braille** fallbacks on text-only terminals, **`z` fullscreen zoom** (with circuit specs & sector legend), and **`o` native OS HD viewer** (Linux/BSD, macOS, Windows).
- **`btop`/`htop`-style interaction**: clickable tabs, sub-tabs, rows, footer buttons, and underlined **`↗` cross-view links** inside `Details & Visuals` (Event → Calendar, Rider ↔ Team, Past Season → Standings) backed by multi-step **Back history** (`Backspace`, `Alt+←`, right-click, `⌫ Back`), hover highlights, OSC 22 hand cursor (where supported), and native `Shift + drag` + `Ctrl+Shift+C` text copy.
- **Developer Mode (`D` / `--dev`)**: live API & disk-cache request inspector with response latency, cache/ETag hit status, and detected terminal graphics protocol.

### ⚡ Deep-Linking CLI, Offline Disk Cache & i18n
- Every CLI subcommand **deep-links directly into the matching TUI screen** by default, or outputs structured stdout with `--cli`, `--json`, or `--format table|json|csv` (auto-detected when piped).
- **ETag-backed local disk cache** for JSON responses and visual assets, enabling instant `--offline` browsing of historical seasons.
- Built-in **English (`en`)** and **French (`fr`)** interface with live switching (`L`).

---

## Screenshots

Captured in **Rio Terminal** with native inline HD circuit maps, rider portraits, and transparent background (`Color::Reset`):

| Live Timing & Track Weather (`gpterm`) | 2026 World Standings (`gpterm standings riders --season 2026`) |
| :---: | :---: |
| ![Live Timing — Fabio Quartararo](docs/screenshots/live.png) | ![2026 Riders Standings — Marc Marquez](docs/screenshots/standings.png) |

| 2020 Season Calendar (`gpterm calendar --season 2020`) | 2020 Andalucia GP Weekend (`gpterm event ANC --season 2020`) |
| :---: | :---: |
| ![2020 Season Calendar](docs/screenshots/calendar.png) | ![2020 Andalucia GP Weekend](docs/screenshots/calendar-event.png) |

| 2025 British GP Race (`gpterm session RAC --event GBR --season 2025`) | 2015 Riders Roster (`gpterm riders --season 2015`) |
| :---: | :---: |
| ![2025 Silverstone Race Classification](docs/screenshots/event.png) | ![2015 Riders Roster — Valentino Rossi](docs/screenshots/riders.png) |

---

## Quick Start

Requires **Rust 1.85+** (Edition 2024). GPterm uses pure-Rust TLS (`rustls`), so **no system OpenSSL dependency** is required on any platform.

### Linux *(tested on Arch Linux)*

Install Rust via [`rustup`](https://rustup.rs/) (or on Arch Linux: `sudo pacman -S rustup && rustup default stable`), then build and install `gpterm`:

```bash
git clone https://github.com/box12a/GPterm.git
cd GPterm
cargo install --path crates/gpterm
```

If `gpterm` is not found after installation, add Cargo's `bin` directory to your `PATH` (add the export line to `~/.bashrc`, `~/.zshrc`, or `~/.profile` to make it permanent — or run `fish_add_path ~/.cargo/bin` on Fish):

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

*(Prefer not to install? Run directly from the repository with `cargo run --release`.)*

### Windows *(tested on Windows 11)*

1. Install **Rust** via `winget` (or download [`rustup-init.exe`](https://rustup.rs/)). When prompted, ensure the **Visual Studio C++ Build Tools** workload is installed for the MSVC linker:
   ```powershell
   winget install Rustlang.Rustup
   ```
2. Open a new **PowerShell** window (so `%USERPROFILE%\.cargo\bin` is loaded into `PATH`), then clone and install:
   ```powershell
   git clone https://github.com/box12a/GPterm.git
   cd GPterm
   cargo install --path crates\gpterm
   ```
3. Launch `gpterm` inside **Rio Terminal**, **WezTerm**, or **Windows Terminal** for crisp TrueColor badges and emoji flags.

### macOS *(supported — community-tested)*

Install Rust via [`rustup`](https://rustup.rs/) (or Homebrew: `brew install rustup && rustup-init`), then build and install:

```bash
git clone https://github.com/box12a/GPterm.git
cd GPterm
cargo install --path crates/gpterm
```

If `gpterm` is not in your `PATH`, add `export PATH="$HOME/.cargo/bin:$PATH"` to `~/.zshrc` and restart your shell. Recommended terminals: **iTerm2**, **Rio Terminal**, **Ghostty**, **Kitty**, or **WezTerm**.

### BSD — FreeBSD / OpenBSD / NetBSD *(supported — community-tested)*

Because GPterm links pure-Rust `rustls` without native OpenSSL bindings, it builds cleanly on BSD systems with Rust 1.85+ (e.g., `pkg install rust` on FreeBSD):

```sh
git clone https://github.com/box12a/GPterm.git
cd GPterm
cargo install --path crates/gpterm
```

Ensure `$HOME/.cargo/bin` is included in your shell `PATH` (`export PATH="$HOME/.cargo/bin:$PATH"`).

### Interactive TUI (Deep-Linking by Default)

```bash
# Launch the default Live Timing dashboard
gpterm

# Jump straight into Standings (BMW M Award, 2025)
gpterm standings bmw --season 2025

# Open a Grand Prix weekend or specific session classification
gpterm event THA --season 2025
gpterm session RAC --event THA --season 2025

# Open Riders or Teams rosters for any season & category
gpterm riders --season 2025 --category motogp
gpterm teams --season 2026 --category moto2
```

### Scriptable CLI & Offline Mode

```bash
# Emit formatted tables, JSON, or CSV directly to stdout (no TUI)
gpterm standings riders --season 2026 --cli
gpterm standings teams --season 2026 --json | jq '.[0:3]'
gpterm session RAC --event THA --season 2025 --format csv > race.csv

# Switch language, browse offline from cache, or open Developer Mode
gpterm --lang fr
gpterm calendar --season 2025 --offline
gpterm --dev
```

---

## Recommended Terminals

For the best visual and interactive experience — including **HD inline rider portraits, team photos, and circuit maps** as well as smooth **mouse click/hover feedback** — a **graphics-capable terminal emulator** (supporting Kitty, iTerm2, or Sixel graphics) is recommended:

- **Tested with:** [Rio Terminal](https://rioterm.com/) (HD inline images, smooth incremental redraws, and mouse hover/clicks verified).
- **Also expected to work:** **Kitty**, **Ghostty**, **WezTerm**, **Foot**, and **iTerm2** *(Kitty, Ghostty, Foot, and XTerm also display the dynamic OSC 22 pointing-hand cursor over clickable elements)*.
- **Text-only terminals** (e.g., COSMIC Terminal, GNOME Terminal, Alacritty) remain fully supported with automatic 2×4 Unicode Braille fallbacks and the `o` shortcut to open cached HD photos and circuit maps in your OS image viewer (plus `--no-images`, `--ascii-flags`, and `--no-mouse` flags).
- **Copy-paste tip:** Hold **`Shift + drag`** to select text natively in your terminal and press **`Ctrl+Shift+C`** to copy (or launch with `--no-mouse`).

---

## Roadmap

GPterm is organized as a strictly modular Cargo workspace (`gpterm-api`, `gpterm-core`, `gpterm-tui`, `gpterm`) so future graphical apps (desktop, tablet, mobile) can reuse `gpterm-core` with zero terminal dependencies.

- ✅ **Milestone 1** — Cargo workspace & `gpterm-api` (Results v1, World Standings v2, Broadcast, Timing Gateway, Media/ETag, fixtures & `wiremock` tests)
- ✅ **Milestone 2** — UI-agnostic `gpterm-core` (multi-era 2027+ formats, official colors/flags, Track Weather, disk cache, EN/FR i18n) & scriptable `gpterm` CLI (`table`/`json`/`csv`)
- ✅ **Milestone 3** — Interactive `gpterm-tui` (Live Timing + standby/countdown, Standings v2, Calendar/Event/Session, historical Riders/Teams + Previous Championships, HD/Braille visuals + `z`/`o`, `btop`-style mouse + `↗` cross-links + Back history, Dev Mode)
- 🚧 **Milestone 4 (Next)** — **Broadcast Delay Sync** (anti-spoiler live buffer), **Session Recording & Local Replay** (`JSONL` capture with play/pause/speed/seek), **Terminal Analysis Charts** (lap gaps, position progression, rider comparisons), and **Configurable Alerts** (red flags, crashes/DNF, fastest laps).

---

## Documentation

- [Documentation Index](docs/README.md)
- [TUI Guide](docs/tui-guide.md) — Views, keyboard & mouse controls, `↗` links, Track Weather, HD/Braille visuals
- [CLI Reference](docs/cli-reference.md) — Subcommands, global flags, piping, and `config.toml`
- [ADR-0001: Modular Workspace Architecture](docs/adr/0001-modular-workspace-architecture.md)
- [ADR-0002: Multi-Era Grand Prix Weekend Formats](docs/adr/0002-multi-era-weekend-formats.md)
- [Agent & Contributor Guidelines](AGENTS.md)
- [Product Specification](.agents/context/product-spec.md)
- [Architecture Blueprint](.agents/context/architecture.md)
- [MotoGP Pulselive API Reference](.agents/context/api-reference.md)

---

## Branching & Contributing

GPterm uses a **lightweight Git Flow** strategy:
- `main` — always stable and tagged (`vX.Y.Z`).
- `develop` — active integration branch.
- `feat/*`, `fix/*`, `docs/*`, `refactor/*`, `chore/*` — short-lived working branches created from `develop`.
- `hotfix/*` — urgent production fixes branched from `main`.

Please read [AGENTS.md](AGENTS.md), [commits-and-git.md](.agents/rules/commits-and-git.md), and [rust-engineering.md](.agents/rules/rust-engineering.md) before contributing.

---

## Credits & API Documentation

GPterm is powered by live and historical championship data from the public MotoGP Pulselive API (`https://api.motogp.pulselive.com/`), documented and reverse-engineered through open community efforts:

- **[box12a/motogp-api-docs](https://github.com/box12a/motogp-api-docs)** — Companion OpenAPI 3.1 specification, Markdown endpoint reference, and live schema drift-check suite covering both MotoGP Pulselive **v1** and **v2** APIs (Results, World Standings v2, Broadcast, and Timing Gateway).
- **[robschmitt/MotoGP-API](https://github.com/robschmitt/MotoGP-API)** — Pioneering community documentation of the MotoGP Pulselive v1 endpoints that helped bootstrap initial discovery.
- **Open-Source Rust Ecosystem** — Built with [Ratatui](https://ratatui.rs/), [ratatui-image](https://github.com/benjajaja/ratatui-image), [Crossterm](https://github.com/crossterm-rs/crossterm), [Reqwest](https://github.com/seanmonstar/reqwest) (`rustls`), [resvg](https://github.com/linebender/resvg), [Tokio](https://tokio.rs/), and [Clap](https://github.com/clap-rs/clap).

---

## Disclaimer

GPterm is an independent, unofficial open-source project and is not affiliated with, endorsed by, or connected to Dorna Sports S.L., MotoGP, or Pulselive. All MotoGP trademarks, official colors, and media assets belong to their respective owners.

---

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
