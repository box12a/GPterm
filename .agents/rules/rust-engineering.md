# Rust Engineering, Naming Conventions, and Quality Standards

All Rust code in **GPterm** must adhere strictly to **Rust Edition 2024**, **RFC 430 Casing Conventions**, the **Rust API Guidelines**, and the architectural boundaries below.

---

## 1. Official Rust Naming Conventions (RFC 430)

| Item | Convention | Good Examples | Bad Examples |
| :--- | :--- | :--- | :--- |
| Cargo package name | `kebab-case` | `gpterm-api`, `gpterm-core` | `gpterm_api`, `GPtermCore` |
| Rust crate / module | `snake_case` | `gpterm_api`, `live_timing` | `liveTiming`, `LiveTiming` |
| Struct, Enum, Trait, Union, Type alias | `UpperCamelCase` | `LapTime`, `SessionStatus`, `TimingFeed` | `lap_time`, `Session_Status` |
| Enum variants | `UpperCamelCase` | `SessionKind::FreePractice`, `Flag::Red` | `SessionKind::FREE_PRACTICE` |
| **Acronyms in `UpperCamelCase`** | **Treat as one word** | `HttpClient`, `SessionUuid`, `BmwAward`, `JsonPayload`, `TuiState` | `HTTPClient`, `SessionUUID`, `BMWAward`, `JSONPayload` |
| Functions, methods, variables, parameters, struct fields | `snake_case` | `fetch_standings`, `season_uuid`, `is_in_pit` | `fetchStandings`, `seasonUUID` |
| Constants (`const`) & `static` | `SCREAMING_SNAKE_CASE` | `DEFAULT_POLL_INTERVAL_MS`, `BASE_API_URL` | `default_poll_interval` |
| Generic type parameters | Concise `UpperCamelCase` | `T`, `E`, `B: Backend`, `C: ApiClient` | `t`, `BACKEND` |
| Lifetimes | Short lowercase | `'a`, `'de`, `'static` | `'Lifetime`, `'A` |
| Declarative / attribute macros | `snake_case!` | `i18n_key!`, `tracing::info!` | `I18nKey!` |
| Derive macros | `UpperCamelCase` | `#[derive(Debug, Clone, Serialize)]` | — |

---

## 2. Idiomatic Rust API Design (Rust API Guidelines)

1. **Getters — No `get_` Prefix**:
   - Use `rider.name()`, `session.status()`, `event.circuit()` — **not** `rider.get_name()`.
   - Reserve `get(&self, key)` / `get_mut(&mut self, key)` strictly for fallible collection lookups returning `Option<&T>`.
2. **Conversions — Strict `as_` / `to_` / `into_` Semantics**:
   - `as_*` — Free/cheap borrowed view (`&self -> &U`, e.g., `as_str()`, `as_millis()`).
   - `to_*` — Expensive conversion or allocation (`&self -> U`, e.g., `to_hex_color()`, `to_csv_row()`).
   - `into_*` — Consumes `self` (`self -> U`, e.g., `into_inner()`, `into_domain()`).
3. **Boolean Predicates**:
   - Prefix with `is_`, `has_`, `can_`, or `should_` (e.g., `session.is_live()`, `rider.is_in_pit()`, `cache.has_fresh_entry()`).
4. **Constructors, Builders, and Standard Conversions**:
   - Use `Type::new(...)` for primary constructors and `Type::with_*(...)` for optional/builder configuration.
   - Implement `Default`, `From<T>`, `TryFrom<T>`, `Display`, and `FromStr` whenever natural instead of inventing custom method names.
5. **Iterators**:
   - Provide `iter()`, `iter_mut()`, and `into_iter()` following standard library conventions.
6. **Standard Trait Derives**:
   - Every public type **must** implement `Debug`.
   - Derive `Clone`, `PartialEq`, `Eq`, `Hash`, `PartialOrd`, `Ord`, and `Default` whenever semantically meaningful.
7. **Type Safety via Newtypes**:
   - Wrap critical domain identifiers and units in strong newtypes (`SeasonUuid(String)`, `EventUuid(String)`, `SessionUuid(String)`, `RiderId(u64)`, `LapTimeMs(u64)`) so callers cannot accidentally swap unrelated IDs.
8. **Module & Import Organization**:
   - Prefer modern Rust module files (`src/standings.rs` + `src/standings/bmw.rs`) over `mod.rs` unless a directory clearly benefits from `mod.rs`.
   - Keep `lib.rs` concise: re-export the clean public surface (`pub use ...`).
   - Group imports cleanly in 4 blocks (enforced/formatted with `rustfmt`):
     1. `std`
     2. External crates
     3. Workspace crates (`gpterm_api`, `gpterm_core`, `gpterm_tui`)
     4. Local crate (`crate::`, `super::`)
   - Avoid wildcard imports (`use foo::*`) outside `#[cfg(test)]` modules or explicit preludes.

---

## 3. Lints, Safety, and Error Handling

### Workspace Clippy Policy (`[workspace.lints]`)
The Cargo workspace must configure:
- `clippy::all = "warn"`
- `clippy::pedantic = "warn"` (with targeted allows for noisy rules such as `module_name_repetitions` and `must_use_candidate` only where appropriate)
- **Strict production bans (`deny` in non-test code)**:
  - `clippy::unwrap_used`
  - `clippy::expect_used`
  - `clippy::panic`
  - `clippy::todo`
  - `clippy::unimplemented`
  - `clippy::dbg_macro`
- Inside `#[cfg(test)]` modules only, `.expect("clear test context")` is permitted.
- Avoid `unsafe` code completely (`#![forbid(unsafe_code)]` at crate roots unless an explicit ADR justifies an exception).

### Error Handling
- **Library crates** (`gpterm-api`, `gpterm-core`, `gpterm-tui`): define structured, domain-specific error enums using `thiserror`.
- **Binary crate** (`gpterm`): use `anyhow` (or `miette`) for rich top-level user-facing error reporting and exit codes.
- Never silently swallow errors; either propagate with `?` and context or log via `tracing` with clear degraded-mode behavior.

---

## 4. Crate Boundaries & Cross-Platform Portability

1. **Strict Dependency Direction**:
   - `gpterm-api`: HTTP, DTOs, endpoint clients, fixture support. **Zero UI/CLI deps.**
   - `gpterm-core`: Domain models, live engine, broadcast delay buffer, JSONL recorder/replayer, cache, alerts, asset/color normalization, i18n. **Depends only on `gpterm-api` and pure-Rust libs. NEVER depends on `ratatui`, `crossterm`, `ratatui-image`, or `clap`.**
   - `gpterm-tui`: Terminal UI (`ratatui`, `crossterm`, `ratatui-image`). Depends on `gpterm-core`.
   - `gpterm`: Binary entry point (`clap`, stdout table/json/csv formatters, deep-link launcher). Depends on `gpterm-core` and `gpterm-tui`.
2. **Multi-Platform Targets (Linux, Windows, macOS, BSD)**:
   - Configure `reqwest` with `default-features = false` and `rustls-tls` (pure Rust TLS, zero OpenSSL system dependency).
   - Resolve config, cache, and replay directories using the `directories` crate (`ProjectDirs`), never hardcoded `~/.config` or `/` path strings.
   - Use `std::path::Path` / `PathBuf` for all filesystem operations.
   - Never assume Linux-only syscalls, GNU coreutils, or Kitty-only terminal features; always provide graceful fallbacks.

---

## 5. Undocumented API Resilience

Because `https://api.motogp.pulselive.com/` is undocumented and may evolve between seasons:
- Annotate API DTO structs with `#[serde(default)]` where fields may be omitted.
- Use `Option<T>` for non-essential or session-dependent fields (e.g., team color, photo URL, sector times, pit status).
- Parse color hex strings and timestamps defensively without panicking on malformed values.
- Log schema surprises via `tracing::debug!` / `tracing::warn!` while degrading gracefully in the UI.
- Never leak raw API DTO structs directly into `gpterm-tui` or `gpterm` CLI; map them cleanly into stable domain types in `gpterm-core`.

---

## 6. Mandatory Testing & Documentation

Every implemented feature or bug fix **must** include:
1. **Unit tests** covering normal paths, edge cases, and error paths.
2. **API tests**: Recorded JSON fixtures under `crates/gpterm-api/tests/fixtures/` + `wiremock` HTTP tests. Any live network smoke test hitting Pulselive **must** be marked `#[ignore = "live MotoGP API test"]` so `cargo test --workspace` stays 100% deterministic and offline-safe.
3. **TUI tests**: Render verification via `ratatui::backend::TestBackend` for new screens/widgets (including color fallback and `--no-images` mode).
4. **Rustdoc**: Document every `pub` crate, module, struct, enum, trait, and function with `///` comments explaining behavior, parameters, and failure modes.
5. **User & API docs**: Update `docs/` and `.agents/context/api-reference.md` whenever behavior or endpoints change.

### Pre-Commit Verification Commands (All Must Pass)
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```
