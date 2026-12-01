# GPterm — Master Agent Governance & Engineering Instructions

> **Single Source of Truth**: This file and the `.agents/` directory define the mandatory rules, architecture, API knowledge, and workflow for every AI agent and contributor working on **GPterm**.

## 1. Project Identity

**GPterm** is a cross-platform Rust application (**Linux, Windows, macOS, BSD**) for following MotoGP championships live and exploring season data via the MotoGP Pulselive API (`https://api.motogp.pulselive.com/`).

- **First target**: A fast, faithful Terminal User Interface (**TUI**) paired with a scriptable **CLI** where subcommands deep-link directly into the matching TUI view by default (`--cli` / `--json` / `--format` emit stdout directly).
- **Long-term architecture**: Strictly decoupled Cargo workspace (`gpterm-api`, `gpterm-core`, `gpterm-tui`, `gpterm`) so future graphical apps (desktop, tablet, mobile) can reuse `gpterm-core` with zero terminal dependencies.
- **Visual fidelity**: Always leverage official API colors and visual assets (flags, circuit maps, rider portraits) to respect MotoGP's official visual identity.
- **License**: Dual-licensed `MIT OR Apache-2.0`.

---

## 2. Non-Negotiable Rules (Always Active)

1. **Read the Journal First**: Before making any edits or diagnosing a bug, read [`.agents/journal/LATEST.md`](.agents/journal/LATEST.md) to understand recent agent changes, active issues, and known gotchas.
2. **Language Policy**:
   - Write **all** source code, identifiers, comments, Rustdoc, commit messages, technical documentation, agent rules, and journal entries in **English**.
   - Never hardcode user-facing UI strings directly in widgets; route them through the `gpterm-core` i18n layer (supporting **English** default and **French**).
3. **Lightweight Git Flow & Branch Protection** (details: [`.agents/rules/commits-and-git.md`](.agents/rules/commits-and-git.md)):
   - `main` holds **only stable releases**. **NEVER** commit directly to `main`, merge into `main`, or tag a release without explicit user approval.
   - `develop` is the permanent integration branch.
   - Start every task from `develop` on a short-lived branch: `feat/<scope>-<slug>`, `fix/<scope>-<slug>`, `refactor/<scope>-<slug>`, `docs/<slug>`, or `chore/<slug>` (`hotfix/<slug>` from `main` only if explicitly instructed).
   - Once all quality gates pass and the journal is updated, merge your completed task branch into `develop` using `git merge --no-ff <branch>` and delete the local feature branch (`git branch -d <branch>`).
   - **NEVER** run `git push`, `git push --force`, or `--no-verify` without explicit user confirmation.
4. **Commit Format (Conventional Commits + Traceability)**:
   - Every commit **must** follow:
     ```text
     <type>(<scope>): <imperative summary in English, <= 72 chars>

     <optional body explaining WHY>

     Journal-Ref: YYYY-MM#NNN
     Agent: <agent-identifier>
     ```
   - Allowed types: `feat`, `fix`, `docs`, `refactor`, `test`, `perf`, `chore`, `ci`, `build`, `style`.
   - Allowed scopes: `api`, `core`, `tui`, `cli`, `i18n`, `cache`, `replay`, `assets`, `docs`, `agents`, `ci`, `workspace`.
5. **Mandatory Modification Journal** (details: [`.agents/rules/journal-protocol.md`](.agents/rules/journal-protocol.md)):
   - Before every commit, append a structured entry (`YYYY-MM#NNN`) to `.agents/journal/YYYY-MM.md` and update `.agents/journal/LATEST.md`.
   - Include files changed, rationale, exact verification commands/results, and any known follow-ups or caveats.
6. **Strict Rust Standards & Quality Gates** (details: [`.agents/rules/rust-engineering.md`](.agents/rules/rust-engineering.md)):
   - Follow **Rust Edition 2024**, **RFC 430 casing conventions**, and the **Rust API Guidelines** (no `get_` getters, proper `as_`/`to_`/`into_`, `is_`/`has_`/`can_` predicates, `UpperCamelCase` acronyms like `HttpClient` / `SessionUuid`).
   - **Zero** `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `dbg!()` in production (non-test) code.
   - Keep `gpterm-core` 100% free of terminal/GUI/CLI dependencies (`ratatui`, `crossterm`, `clap`, etc.).
   - Use `reqwest` with `rustls` (no native OpenSSL) for cross-platform portability (Linux/Windows/macOS/BSD).
   - Every implemented feature **must** ship with unit tests (plus JSON fixtures + `wiremock` for API code, `ratatui::backend::TestBackend` for TUI views), Rustdoc on public items, and updated user/API docs.
   - Before every Rust commit, all three commands must pass with zero warnings:
     ```bash
     cargo fmt --all -- --check
     cargo clippy --workspace --all-targets --all-features -- -D warnings
     cargo test --workspace
     ```
7. **Undocumented API Resilience & Discovery**:
   - Treat `api.motogp.pulselive.com` schemas as volatile: deserialize defensively (`#[serde(default)]`, `Option<T>`).
   - Whenever you discover a new endpoint, parameter, or response quirk, document it in [`.agents/context/api-reference.md`](.agents/context/api-reference.md) and capture a fixture.

---

## 3. Repository Knowledge Index

Read these files on demand based on your current task:

| Category | File | Purpose |
| :--- | :--- | :--- |
| **Git & Commits** | [`.agents/rules/commits-and-git.md`](.agents/rules/commits-and-git.md) | Lightweight Git Flow, branch naming, merge rules, Conventional Commits + trailers |
| **Journal Protocol** | [`.agents/rules/journal-protocol.md`](.agents/rules/journal-protocol.md) | How to log changes and investigate regressions across agents |
| **Rust Engineering** | [`.agents/rules/rust-engineering.md`](.agents/rules/rust-engineering.md) | RFC 430 naming, Rust API Guidelines, Clippy config, error handling, testing |
| **Product Spec** | [`.agents/context/product-spec.md`](.agents/context/product-spec.md) | Features, categories, CLI/TUI deep-link contract, visual identity, F1-inspired features |
| **Architecture** | [`.agents/context/architecture.md`](.agents/context/architecture.md) | Multi-crate layout, dependency graph, UI-agnostic state machine, caching, milestones |
| **API Reference** | [`.agents/context/api-reference.md`](.agents/context/api-reference.md) | Living MotoGP Pulselive API endpoint catalog (Results, Broadcast, Live Timing, Assets) |
| **Latest Journal** | [`.agents/journal/LATEST.md`](.agents/journal/LATEST.md) | Last 10 agent entries & active issues (always read at session start) |
| **Journal Template** | [`.agents/journal/TEMPLATE.md`](.agents/journal/TEMPLATE.md) | Copy-paste schema for new journal entries |

---

## 4. Specialized Skills (`.agents/skills/`)

Activate the relevant skill before executing its corresponding workflow:

- `agent-workflow` ([`.agents/skills/agent-workflow/SKILL.md`](.agents/skills/agent-workflow/SKILL.md)): End-to-end session startup, branching, journaling, commit, and merge-to-`develop` checklist.
- `motogp-api-discovery` ([`.agents/skills/motogp-api-discovery/SKILL.md`](.agents/skills/motogp-api-discovery/SKILL.md)): Probing, documenting, fixture-recording, and modeling MotoGP Pulselive endpoints.
- `rust-feature-dod` ([`.agents/skills/rust-feature-dod/SKILL.md`](.agents/skills/rust-feature-dod/SKILL.md)): Strict Rust Definition of Done verification before committing any feature or fix.
