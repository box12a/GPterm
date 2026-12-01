# GPterm Agent Journal — Latest Entries

> Rolling window of the **10 most recent agent modifications**. Always read this file at the start of every session. Full monthly archives live in `.agents/journal/YYYY-MM.md`.

## Active Issues & Known Gotchas

- **Constructors/Teams Standings Aggregation**: Direct `/results/standings/constructors` and `/results/standings/teams` return HTTP `400` on Pulselive v1 (`standings/files` returns PDF links); `gpterm-core` provides transparent `is_derived: true` aggregation with official PDF links.
- **Distinct Category UUIDs Across APIs**: Results API, Broadcast `/teams`, and Broadcast `/events` use different category UUIDs — always bridge them via numeric `legacy_id` / `timing_id` (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
- **Host System Skill Directory**: `/skills/system/` is intentionally ignored in `.gitignore` and must not be deleted or modified.

---

## [2026-12#010] Add binary visual asset disk cache, structured `TrackWeather`, and TUI i18n keys

- **Timestamp (UTC)**: 2026-12-01T21:20:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/core-asset-cache-and-tui-i18n`
- **Scope**: `core`
- **Commit**: Linked via `Journal-Ref: 2026-12#010`

### Summary
Added binary disk caching for official MotoGP visual assets (`PNG`/`JPG`/`SVG` + `ETag` `304`), structured `TrackWeather` (sky, track surface, air/asphalt temps, humidity, icon), and all `en`/`fr` TUI & weather i18n keys in `gpterm-core`.

### Files Changed
- `[MOD]` `crates/gpterm-core/Cargo.toml`, `crates/gpterm-core/src/{cache/mod.rs,domain/mod.rs,i18n/mod.rs,lib.rs,service.rs}`, `crates/gpterm-core/tests/core_tests.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (28 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- Next: `feat/tui-ratatui-and-deep-link` from `develop`.

---

## [2026-12#009] Parse test `fastest_lap`, label `AVG KM/H` vs `TOP KM/H`, and normalize `DNF` status codes

- **Timestamp (UTC)**: 2026-12-01T20:47:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/cli-classification-display`
- **Scope**: `cli`
- **Commit**: Linked via `Journal-Ref: 2026-12#009`

### Summary
Added `fastest_lap` support for `test=true` classifications, distinguished `AVG KM/H` (`MOY KM/H`) vs `TOP KM/H` (`MAX KM/H`) headers via `SpeedKind`, normalized `OUTSTND`/`NOTFINISHFIRST` to compact `DNF` labels, suppressed `0.000` gaps / `0.0` speeds on DNFs, and documented quirk #11.

### Files Changed
- `[MOD]` `crates/gpterm-api/src/models/results.rs`, `crates/gpterm-core/src/{domain/mod.rs,i18n/mod.rs,service.rs}`, `crates/gpterm/src/output/table.rs`, tests, `.agents/context/api-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (27 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#008] Default `event` and `session` commands to live or latest event when omitted

- **Timestamp (UTC)**: 2026-12-01T20:40:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/core-default-latest-event`
- **Scope**: `core`
- **Commit**: Linked via `Journal-Ref: 2026-12#008`

### Summary
Made event selection optional on `gpterm event` and `gpterm session <SESSION>`, adding `select_latest_event` (`LIVE` -> latest finished/started -> earliest upcoming) with deterministic unit tests, CLI tests, and updated `docs/cli-reference.md`.

### Files Changed
- `[MOD]` `crates/gpterm-core/src/{app/mod.rs,lib.rs,service.rs}`, `crates/gpterm-core/tests/core_tests.rs`, `crates/gpterm/src/{cli.rs,runner.rs}`, `crates/gpterm/tests/cli.rs`, `docs/cli-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (25 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#007] Handle string-form `session_files` URLs on official test sessions

- **Timestamp (UTC)**: 2026-12-01T20:28:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/api-session-files-deser`
- **Scope**: `api`
- **Commit**: Linked via `Journal-Ref: 2026-12#007`

### Summary
Implemented a custom `serde::de::Visitor` on `DocumentFileDto` to accept both structured objects (`{"url", "menu_position"}`) and bare URL strings (`"https://.../Classification.pdf"`) returned by `/results/sessions` on official test events (e.g., 2027 `VC1`), added a unit regression test, and documented quirk #10.

### Files Changed
- `[MOD]` `crates/gpterm-api/src/models/common.rs`, `crates/gpterm-api/tests/deserialization.rs`, `.agents/context/api-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (24 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#006] Fix live timing deserialization for unclassified riders (`pos: -1`) and preserve map error diagnostics

- **Timestamp (UTC)**: 2026-12-01T19:58:00Z
- **Agent**: `Antigravity`
- **Branch**: `fix/api-live-timing-negative-pos`
- **Scope**: `api`
- **Commit**: Linked via `Journal-Ref: 2026-12#006`

### Summary
Fixed live `livetiming-lite` deserialization when `NC` riders emit `"pos": -1` by introducing `deserialize_opt_positive_u32` / `deserialize_opt_u32_lossy`, replacing untagged `MapOrSeq` with a real `serde::de::Visitor`, displaying `NC` in CLI live timing tables, and adding a real `pos: -1` regression fixture.

### Files Changed
- `[MOD]` `crates/gpterm-api/src/models/{common,live_timing,results}.rs`, `crates/gpterm-core/src/service.rs`, `crates/gpterm/src/output/table.rs`, fixtures & tests, `.agents/context/api-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (24 passed, 1 ignored), `cargo doc` -> PASS

### Known Issues & Follow-ups
- None.

---

## [2026-12#005] Implement gpterm CLI subcommands, TrueColor ANSI table/JSON/CSV formatters, and CLI docs

- **Timestamp (UTC)**: 2026-12-01T19:47:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/cli-commands-and-formatters`
- **Scope**: `cli`
- **Commit**: Linked via `Journal-Ref: 2026-12#005`

### Summary
Implemented the full `gpterm` CLI binary (`live`, `standings riders|bmw|teams|constructors`, `calendar`, `event`, `session`, `riders`, `teams`, `cache info|clear`), `Route` deep-link mapping, TrueColor ANSI MotoGP colored tables, JSON/CSV exporters, `en`/`fr` i18n, wiremock CLI integration tests, and `docs/cli-reference.md`.

### Files Changed
- `[MOD]` `crates/gpterm/src/main.rs`, `docs/README.md`, `README.md`
- `[NEW]` `crates/gpterm/src/{lib,cli,runner}.rs`, `crates/gpterm/src/output/{mod,ansi,table,json_out,csv_out}.rs`, `crates/gpterm/tests/cli.rs`, `docs/cli-reference.md`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (24 passed, 1 ignored), `cargo doc`, `cargo run -- --help` -> PASS

### Known Issues & Follow-ups
- Next: Stage 4 / Milestone 3 (`gpterm-tui` Ratatui + Crossterm + adaptive `ratatui-image` + default CLI -> TUI deep-linking) branched from `develop`.

---

## [2026-12#004] Implement gpterm-core domain, multi-era GP formats, colors/flags, disk cache, and i18n

- **Timestamp (UTC)**: 2026-12-01T19:42:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/core-domain-cache-i18n`
- **Scope**: `core`
- **Commit**: Linked via `Journal-Ref: 2026-12#004`

### Summary
Implemented UI-agnostic `gpterm-core` with multi-era `WeekendFormat` detection (pre-2023 / 2023–2026 / 2027+), official hex colors & WCAG contrast, ISO/IOC flag emojis, compile-time `en`/`fr` i18n, `config.toml`, TTL/offline `DiskCache`, `Route`/`Action` types, and `MotoGpService` with automatic color enrichment.

### Files Changed
- `[MOD]` `Cargo.toml`, `Cargo.lock`, `crates/{gpterm-core,gpterm}/Cargo.toml`, `.agents/context/api-reference.md`
- `[NEW]` `crates/gpterm-core/src/{error,service}.rs`, `{assets,i18n,config,cache,domain,app}/...`, `tests/core_tests.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (20 passed, 1 ignored), `cargo doc`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- Next: `feat/cli-commands-and-formatters` from `develop` to implement the `gpterm` CLI and table/JSON/CSV formatters.

---

## [2026-12#003] Implement gpterm-api Pulselive HTTP client, real fixtures, and wiremock tests

- **Timestamp (UTC)**: 2026-12-01T19:25:00Z
- **Agent**: `Antigravity`
- **Branch**: `feat/api-pulselive-client`
- **Scope**: `api`
- **Commit**: Linked via `Journal-Ref: 2026-12#003`

### Summary
Verified `api.motogp.pulselive.com/motogp/v1` live, recorded 16 real JSON fixtures (+ synthetic 2027 weekend sessions), updated `.agents/context/api-reference.md`, and implemented `gpterm-api` (`reqwest` + `rustls`, backoff retries, `ETag` 304 support, binary asset downloads, mockable `MotoGpClient` trait, and defensive DTOs for Results, Broadcast, and Timing Gateway).

### Files Changed
- `[MOD]` `Cargo.toml`, `.agents/context/api-reference.md`, `crates/gpterm-api/src/lib.rs`
- `[NEW]` `crates/gpterm-api/src/{error,types,client}.rs`, `endpoints/*.rs`, `models/*.rs`
- `[NEW]` `crates/gpterm-api/tests/fixtures/*.json` (17 fixtures), `tests/{deserialization,http_client,live_smoke}.rs`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline` (15 passed, 1 ignored), `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --offline` -> PASS

### Known Issues & Follow-ups
- Next: Stage 3 / Milestone 2 (`gpterm-core` domain, `WeekendFormat`, disk cache, i18n EN/FR, and `gpterm` CLI `--cli` stdout mode) branched from `develop`.

---

## [2026-12#002] Bootstrap Cargo workspace, strict Clippy lints, and multi-era GP format docs

- **Timestamp (UTC)**: 2026-12-01T19:10:00Z
- **Agent**: `Antigravity`
- **Branch**: `chore/workspace-bootstrap`
- **Scope**: `workspace`
- **Commit**: Linked via `Journal-Ref: 2026-12#002`

### Summary
Documented multi-era MotoGP Grand Prix weekend formats (historical pre-2023, 2023–2026, and 2027+ split Sprint/GP grids & no MotoGP WarmUp) in `product-spec.md`, `architecture.md`, and `ADR-0002`, and initialized the 4-crate Rust Edition 2024 Cargo workspace with strict Clippy/rustfmt configuration and `rustls` dependencies.

### Files Changed
- `[MOD]` `.agents/context/{product-spec,architecture}.md`, `docs/README.md`
- `[NEW]` `docs/adr/0002-multi-era-weekend-formats.md`, `Cargo.toml`, `Cargo.lock`, `rustfmt.toml`, `clippy.toml`
- `[NEW]` `crates/{gpterm-api,gpterm-core,gpterm-tui,gpterm}/...`

### Verification
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`, `cargo test --workspace --offline`, `cargo tree -p gpterm-core` -> PASS

### Known Issues & Follow-ups
- Next: `feat/api-pulselive-client` from `develop` to verify live Pulselive API schemas, capture fixtures, and implement `gpterm-api`.

---

## [2026-12#001] Bootstrap multi-agent workspace, Git Flow rules, Rust standards, and architecture docs

- **Timestamp (UTC)**: 2026-12-01T18:50:00Z
- **Agent**: `Antigravity`
- **Branch**: `main` *(initial repository bootstrap before branching `develop`)*
- **Scope**: `agents`
- **Commit**: Linked via `Journal-Ref: 2026-12#001`

### Summary
Initialized the GPterm Git repository on `main`, established the multi-agent governance structure (`AGENTS.md`, `.agents/`, `CLAUDE.md`, `.cursor/rules/gpterm.mdc`), defined lightweight Git Flow branching rules and Conventional Commits with journal traceability, documented strict Rust Edition 2024 / RFC 430 / Rust API Guidelines engineering standards, created the product specification, hexagonal workspace blueprint, and initial MotoGP Pulselive API registry, and added dual `MIT OR Apache-2.0` licensing.

### Files Changed
- `[MOD]` `.gitignore`, `README.md`
- `[NEW]` `LICENSE-MIT`, `LICENSE-APACHE`, `AGENTS.md`, `CLAUDE.md`, `.cursor/rules/gpterm.mdc`
- `[NEW]` `.agents/rules/{commits-and-git,journal-protocol,rust-engineering}.md`
- `[NEW]` `.agents/context/{product-spec,architecture,api-reference}.md`
- `[NEW]` `.agents/skills/{agent-workflow,motogp-api-discovery,rust-feature-dod}/SKILL.md`
- `[NEW]` `.agents/journal/{TEMPLATE,2026-12,LATEST}.md`
- `[NEW]` `docs/README.md`, `docs/adr/0001-modular-workspace-architecture.md`

### Key Decisions & API Quirks
- Single source of truth in `AGENTS.md` + `.agents/` with thin pointers for Claude Code and Cursor.
- Lightweight Git Flow: `main` human-gated, `develop` integration, short-lived branches merged with `--no-ff`.
- `/skills/system/` preserved and ignored in `.gitignore`.

### Verification
- `git init -b main`, structural/size/frontmatter validation, initial commit on `main`, and `develop` branch creation -> PASS

### Known Issues & Follow-ups
- Next: Stage 2 / Milestone 1 (Cargo workspace + `gpterm-api`) branched from `develop`.
