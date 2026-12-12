# GPterm

**GPterm** is a cross-platform Rust terminal application (TUI + CLI) for following MotoGP championships live and exploring historical season data through the MotoGP Pulselive API (`https://api.motogp.pulselive.com/`).

Designed with a strictly modular Cargo workspace (`gpterm-api`, `gpterm-core`, `gpterm-tui`, `gpterm`), GPterm starts as a fast, faithful Terminal User Interface while keeping all domain logic UI-agnostic for future desktop, tablet, and mobile graphical frontends.

> **Status:** Milestone 3 complete on `develop` — `gpterm-api`, UI-agnostic `gpterm-core` (multi-era GP formats incl. 2027+, official colors/flags, Track Weather, JSON + binary asset disk cache, EN/FR i18n), the interactive Ratatui TUI (`gpterm-tui` with PNG/JPG/SVG images & transparent terminal theme), and the deep-linking `gpterm` CLI (`table` / `json` / `csv`) are implemented and tested. Broadcast Delay Sync, Session Recording/Replay, Charts & Alerts come next in Milestone 4.

---

## Planned Highlights

- **Live Timing Across All Sessions & Categories**: Follow Free Practice (FP1/FP2), Practice, Qualifying (Q1/Q2), Sprint, WarmUp, Race, Pre-Season Tests, and every championship category dynamically exposed by the API (MotoGP, Moto2, Moto3, MotoE, and more).
- **Beyond Live Timing (Results + Broadcast APIs)**: Season calendars across years, world standings (Riders, Constructors, Teams, Independent, Rookies, BMW M Award), detailed session classifications, circuit info, rider/team profiles, and broadcast data.
- **Official MotoGP Visual Identity**: Uses official API color codes (24-bit TrueColor with 256-color fallback) and official visual assets (country flags, circuit layouts, rider portraits) via adaptive terminal image rendering (`ratatui-image` for Kitty/Sixel/iTerm2/Halfblocks) with clean Unicode/ISO fallbacks and `--no-images`.
- **Deep-Linked TUI + Scriptable CLI**:
  - `gpterm` launches the interactive TUI.
  - Subcommands such as `gpterm standings bmw --season 2025` open directly onto the matching TUI view by default.
  - Add `--cli`, `--json`, or `--format table|json|csv` to emit structured output directly to stdout without launching the TUI.
- **Motorsport Power Features**:
  - **Broadcast Delay Sync** (anti-spoiler live timing buffer to match your TV/stream delay).
  - **Session Recording & Local Replay** (JSONL live capture with play/pause/speed/seek).
  - **Smart Disk Cache & Offline Browsing** for historical seasons and official assets.
  - **Terminal Charts & Session Analysis** (lap gaps, position progression, rider comparisons, sector breakdowns).
  - **Configurable Alerts** (red flags, crashes/DNF, session start, fastest laps).
- **Cross-Platform & Multilingual**: Built for Linux, Windows, macOS, and BSD (pure-Rust TLS via `rustls`), with i18n support (English default, French included).

---

## Recommended Terminals

For the best visual and interactive experience — including **HD inline rider portraits, team photos, and circuit maps** as well as smooth **mouse click/hover feedback** — a **graphics-capable terminal emulator** (supporting Kitty, iTerm2, or Sixel graphics) is recommended:

- **Tested with:** [Rio Terminal](https://rioterm.com/) (HD inline images and mouse hover/clicks verified).
- **Also expected to work:** other modern graphics-capable terminals such as **Kitty**, **Ghostty**, **WezTerm**, **Foot**, and **iTerm2**.
- **Text-only terminals** (e.g., COSMIC Terminal, GNOME Terminal, Alacritty) remain fully supported with automatic 2×4 Unicode Braille fallbacks and the `o` shortcut to open cached HD photos and circuit maps in your OS image viewer (or `--no-images` / `--no-mouse` if preferred).

---

## Documentation

- [Documentation Index](docs/README.md)
- [TUI Guide](docs/tui-guide.md)
- [CLI Reference](docs/cli-reference.md)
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
