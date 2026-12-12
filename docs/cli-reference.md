# GPterm CLI Reference

`gpterm` provides a single cross-platform binary supporting both interactive TUI navigation (deep-linked by default on TTYs) and scriptable stdout output (`--cli`, `--json`, `--format table|json|csv`).

---

## Global Options

| Flag | Description |
| :--- | :--- |
| `--cli` | Print output directly to stdout instead of launching the interactive TUI |
| `--json` | Shorthand for `--cli --format json` (machine-readable JSON for `jq` / scripts) |
| `--format <table\|json\|csv>` | Select stdout output format (implies `--cli`) |
| `--lang <en\|fr>` | Override interface language (default: `config.toml` > OS `LANG`/`LC_ALL` > `en`) |
| `--offline` | Serve strictly from the local disk cache with zero network requests |
| `--refresh` | Bypass disk cache reads and force a fresh fetch from the MotoGP API *(in TUI mode, applies to the initial startup fetch then resumes normal caching; press `r` for one-shot refreshes)* |
| `--no-color` | Disable 24-bit TrueColor ANSI official MotoGP colors (also respects `NO_COLOR`) |
| `--no-images` | Disable terminal image rendering in TUI views |
| `--ascii-flags` | Render fixed-width `[ES]`/`[FR]` ASCII tags instead of Unicode flag emojis in TUI tables |
| `--no-mouse` | Disable mouse click and scroll capture in the TUI (direct terminal text selection without holding `Shift`) |
| `--dev` | Enable Developer Mode: opens the API & cache request drawer in TUI, or prints a request trace summary to `stderr` in `--cli`/`--json` mode |

> **Piping / Non-TTY Behavior**: When stdout is piped (e.g., `gpterm standings bmw --season 2025 | jq`) or redirected to a file, GPterm automatically behaves as `--cli` and disables ANSI color escapes.

---

## Subcommands

### Live Timing

Displays the active or latest session with exact status badges (`LIVE`, `RED FLAG`, `INTERRUPTED`, `DELAYED`, or `FINISHED`), official rider colors, country flags, and pit status:
```bash
gpterm live --cli
gpterm live --json
gpterm live --cli --lang fr
```

### Championship Standings (Riders, BMW M Award, Teams, Constructors)
```bash
# Riders World Championship (default: current season, MotoGP)
gpterm standings riders --season 2025 --category motogp --cli

# BMW M Award (MotoGP Qualifying Standings)
gpterm standings bmw --season 2025 --cli
gpterm standings bmw --season 2025 --json
gpterm standings bmw --season 2025 --format csv

# Teams & Constructors Championship Standings
gpterm standings teams --season 2025 --cli
gpterm standings constructors --season 2025 --cli --lang fr
```

### Season Calendar & Grand Prix Weekends
```bash
# Season calendar (add --tests to include pre-season / post-season tests)
gpterm calendar --season 2025 --cli
gpterm calendar --season 2027 --tests --cli

# Latest / live event automatically when no event name is provided
gpterm event --cli
gpterm event --season 2025 --cli

# Specific Grand Prix weekend details (dynamically detects pre-2023, 2023–2026, and 2027+ formats)
gpterm event THA --season 2025 --cli
gpterm event Qatar --season 2022 --cli
```

### Session Classifications
```bash
# Supports FP1, FP2, FP3, FP4, PR, Q1, Q2, SQ (2027+ Sprint Qualifying), SPR, WUP, SL, RAC, TEST
# Omit --event to automatically target the live or most recent event
gpterm session FP1 --cli
gpterm session RAC --event THA --season 2025 --cli
gpterm session Q2 --event THA --season 2025 --cli
gpterm session PR --event THA --season 2025 --format csv
```

### Riders & Teams Rosters (Official Colors & Flags)
```bash
gpterm riders --season 2025 --category motogp --cli
gpterm teams --season 2025 --category motogp --cli
```

### Disk Cache Management
```bash
gpterm cache info
gpterm cache info --json
gpterm cache clear
```

---

## Configuration File (`config.toml`)

GPterm loads optional user settings from the standard OS configuration directory:
- **Linux / BSD**: `$XDG_CONFIG_HOME/gpterm/config.toml` (typically `~/.config/gpterm/config.toml`)
- **macOS**: `~/Library/Application Support/org.gpterm.gpterm/config.toml`
- **Windows**: `%APPDATA%\gpterm\gpterm\config\config.toml`

Example `config.toml`:
```toml
locale = "fr"
default_category = "motogp"
broadcast_delay_secs = 0
live_poll_interval_ms = 3000
show_images = true
enable_colors = true
emoji_flags = true
```
