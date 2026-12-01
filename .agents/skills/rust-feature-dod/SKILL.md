---
name: rust-feature-dod
description: >-
  Strict Rust Definition of Done checklist for GPterm features and bug fixes.
  Use before committing any Rust code to validate RFC 430 naming, Rust API
  Guidelines, crate boundaries, zero-panic production code, cross-platform
  portability, unit/wiremock/TestBackend tests, i18n, Rustdoc, rustfmt, and
  clippy -D warnings.
---

# Rust Feature Definition of Done (GPterm)

Verify every item in this checklist before journaling and committing any Rust change.

## 1. Architecture & Crate Boundaries

- [ ] `gpterm-core` has **zero** dependency on `ratatui`, `crossterm`, `ratatui-image`, or `clap`.
- [ ] Raw MotoGP API DTOs stay inside `gpterm-api` and are mapped to typed domain models in `gpterm-core`.
- [ ] New UI views/commands are reachable via `gpterm_core::app::Route` so CLI deep-linking and future GUIs stay aligned.
- [ ] Cross-platform safe: pure-Rust TLS (`rustls`), paths via `PathBuf` + `directories::ProjectDirs`, no OS-specific assumptions blocking Linux/Windows/macOS/BSD.

## 2. Rust Naming & Idioms (RFC 430 + Rust API Guidelines)

- [ ] Types, traits, enums, variants use `UpperCamelCase` with acronyms treated as words (`HttpClient`, `SessionUuid`, `BmwAward`, `TuiApp`).
- [ ] Functions, methods, variables, fields, modules use `snake_case`; constants/statics use `SCREAMING_SNAKE_CASE`.
- [ ] Simple getters omit `get_` (`rider.name()`, not `rider.get_name()`).
- [ ] Conversions follow `as_*` (borrow), `to_*` (allocate/compute), `into_*` (consume `self`).
- [ ] Predicates use `is_*`, `has_*`, `can_*`.
- [ ] Public types implement `Debug` (and `Clone`, `PartialEq`, `Eq`, `Default` where appropriate).
- [ ] Critical identifiers/units use typed newtypes where applicable.

## 3. Safety & Error Handling

- [ ] **Zero** `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `dbg!()` in non-test production code.
- [ ] Library errors use `thiserror`; binary errors use `anyhow`.
- [ ] No `unsafe` code introduced without an explicit approved ADR.

## 4. Visual Identity & i18n (When Touching UI/CLI)

- [ ] Official API colors used when available, with graceful 256-color fallback.
- [ ] Image rendering supports adaptive terminal protocols + clean Unicode/ISO fallback + `--no-images`.
- [ ] All user-facing UI strings go through `gpterm-core::i18n` with both **English (`en`)** and **French (`fr`)** entries.
- [ ] CLI subcommands deep-link into TUI by default and honor `--cli`, `--json`, `--format`, and non-TTY stdout.

## 5. Tests & Documentation

- [ ] Unit tests cover happy paths, edge cases, and error paths.
- [ ] API endpoints include JSON fixtures + `wiremock` tests (live tests marked `#[ignore]`).
- [ ] TUI components/views include `ratatui::backend::TestBackend` tests.
- [ ] All new `pub` items have clear English `///` Rustdoc comments.
- [ ] Relevant files in `docs/` and `.agents/context/` are updated.

## 6. Mandatory Automated Commands (All Must Exit 0)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```
