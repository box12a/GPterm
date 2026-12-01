# ADR-0001: Modular Workspace Architecture and Core Technical Decisions

- **Status**: Accepted
- **Date**: 2026-12-01
- **Decision Makers**: Project Owner & Architecture Bootstrap

## Context

GPterm aims to deliver a high-craft MotoGP live timing, results, and broadcast companion application in Rust. While the initial target is a cross-platform Terminal User Interface (TUI) paired with a command-line interface (CLI), the project explicitly requires long-term modularity so that desktop, tablet, and mobile graphical applications can reuse the exact same API client, domain models, live timing engine, caching, and replay capabilities without rewriting business logic.

GPterm must run cleanly across Linux distributions, Windows, macOS, and BSD systems, consume an undocumented public REST/JSON API (`https://api.motogp.pulselive.com/`), preserve MotoGP's official visual language (colors and media assets), and support rigorous multi-agent development.

## Decisions

### 1. Strict Multi-Crate Cargo Workspace (Hexagonal / Ports & Adapters)
We structure the Rust repository as a 4-crate workspace:
- `crates/gpterm-api`: Async HTTP client, tolerant `serde` DTOs, endpoint definitions, ETag/cache headers, and fixture-backed tests.
- `crates/gpterm-core`: Pure domain models, UI-agnostic state machine/controller, live polling + broadcast delay buffer, JSONL session recorder/replayer, disk cache manager, asset/color normalizer, alerts engine, and i18n (`en`/`fr`). **Strictly zero dependency on terminal or GUI libraries (`ratatui`, `crossterm`, `clap`, etc.).**
- `crates/gpterm-tui`: `ratatui` + `crossterm` terminal frontend implementing official 24-bit color theming (with 256-color fallback), adaptive image rendering (`ratatui-image` with Unicode/ISO fallbacks), charts, and interactive views.
- `crates/gpterm`: Main binary crate using `clap`, coordinating CLI subcommands, TUI deep-linking, and stdout formatters (`table`, `json`, `csv`).

### 2. Cross-Platform Portability (`rustls` + Standard OS Directories)
- Use `reqwest` configured with `rustls` (pure Rust TLS) rather than system OpenSSL to eliminate cross-compilation and BSD/Windows/macOS linking friction.
- Use standard OS directory conventions (`directories` crate) for config, disk cache, and replay recordings.

### 3. CLI / TUI Interaction Contract
- Launching `gpterm` with no subcommand opens the interactive TUI.
- Invoking a data subcommand (e.g., `gpterm standings bmw --season 2025`) **deep-links directly into the corresponding TUI screen by default**.
- Passing `--cli`, `--json`, or `--format table|json|csv` outputs directly to stdout without starting the TUI (supporting scripting and pipelines).

### 4. Adaptive Official Asset Rendering
- Official API color codes are first-class domain data in `gpterm-core` and rendered in 24-bit TrueColor with graceful 256-color fallback.
- Official images (flags, circuit maps, rider portraits) are cached locally and rendered in the TUI via `ratatui-image` (auto-detecting Kitty, Sixel, iTerm2, or Halfblocks) with clean Unicode/ISO fallbacks and a `--no-images` switch.

### 5. Rust Edition, Quality Gates, and Naming Standards
- Target Rust **Edition 2024**.
- Enforce RFC 430 casing conventions and Rust API Guidelines across all crates.
- Enforce `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `clippy::pedantic` (selectively configured), and `deny` on `unwrap_used`, `expect_used`, and `panic` in non-test code.

### 6. Lightweight Git Flow & Multi-Agent Governance
- Maintain `main` (always stable, SemVer-tagged) and `develop` (active integration), with short-lived `feat/*`, `fix/*`, `docs/*`, `refactor/*`, `chore/*` branches merged into `develop` using `--no-ff`, and `hotfix/*` from `main` for emergencies.
- Protect `main` and all remote `git push` operations behind explicit human approval.
- Maintain a versioned agent modification journal under `.agents/journal/`.

### 7. Licensing & Language
- Dual-licensed under `MIT OR Apache-2.0` (Rust ecosystem standard).
- English for all code, commits, documentation, and agent rules; UI designed for i18n (`en` default + `fr`).

## Consequences

### Positive
- Future mobile/desktop frontends (Tauri, Iced, Dioxus, Flutter Rust Bridge, UniFFI) can bind directly to `gpterm-core` with zero terminal baggage.
- Undocumented API schema changes are isolated inside `gpterm-api` and caught early via recorded JSON fixtures.
- Multi-agent sessions remain traceable, consistent, and safe against accidental changes to stable releases.

### Trade-offs
- Slightly higher initial boilerplate compared to a single crate.
- Strict Clippy and journal discipline adds a small per-task overhead, offset by far fewer regressions and faster debugging across agent handoffs.
