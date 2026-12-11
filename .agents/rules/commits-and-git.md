# Git Flow, Branching Strategy, and Commit Conventions

This document defines the mandatory Git workflow and commit message format for all agents and contributors working on **GPterm**.

---

## 1. Branching Model: Lightweight Git Flow

GPterm follows a **lightweight Git Flow** strategy to keep `main` strictly stable while enabling rapid, traceable development across multiple agents.

### Permanent Branches

| Branch | Purpose | Stability Guarantee | Agent Write Permission |
| :--- | :--- | :--- | :--- |
| `main` | Stable, release-ready versions tagged with SemVer (`vX.Y.Z`) | Always compiles, passes all checks, manually verified | **FORBIDDEN** without explicit human approval |
| `develop` | Continuous integration branch for upcoming releases | Always compiles and passes `fmt`, `clippy`, and `test` | Merge completed task branches via `--no-ff` only |

### Short-Lived Working Branches

Every unit of work **must** start on a dedicated branch created from `develop` (except `hotfix/*`, which branches from `main` only when explicitly instructed by the user):

| Prefix | Base Branch | Merge Target | Naming Pattern | Example |
| :--- | :--- | :--- | :--- | :--- |
| `feat/` | `develop` | `develop` | `feat/<scope>-<short-kebab-slug>` | `feat/api-bmw-award-endpoint` |
| `fix/` | `develop` | `develop` | `fix/<scope>-<short-kebab-slug>` | `fix/tui-flag-fallback` |
| `refactor/` | `develop` | `develop` | `refactor/<scope>-<short-kebab-slug>` | `refactor/core-polling-state` |
| `docs/` | `develop` | `develop` | `docs/<short-kebab-slug>` | `docs/api-broadcast-endpoints` |
| `chore/` | `develop` | `develop` | `chore/<short-kebab-slug>` | `chore/ci-bsd-check` |
| `hotfix/` | `main` *(user only)* | `main` + `develop` | `hotfix/<short-kebab-slug>` | `hotfix/live-timing-crash` |

### Branch Lifecycle Rules for Agents

1. **Before starting work**:
   ```bash
   git status
   git checkout develop
   git checkout -b feat/<scope>-<short-kebab-slug>
   ```
2. **During work**:
   - Make small, atomic, tested commits on your working branch.
   - Update `.agents/journal/YYYY-MM.md` and `.agents/journal/LATEST.md` before every commit.
3. **Finishing a task**:
   - Ensure all quality gates pass (`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`).
   - Switch to `develop` and merge with `--no-ff` to preserve feature history:
     ```bash
     git checkout develop
     git merge --no-ff feat/<scope>-<short-kebab-slug> -m "merge(develop): integrate feat/<scope>-<short-kebab-slug>"
     git branch -d feat/<scope>-<short-kebab-slug>
     ```
4. **Releasing to `main` (Human-Gated Only)**:
   - An agent **must NEVER** commit directly to `main`, merge `develop` into `main`, or create a release tag unless the user explicitly asks to cut a release.
   - When the user approves a release: merge `develop` -> `main` with `--no-ff`, tag `vX.Y.Z`, and record the release in the journal.
5. **Remote Operations (Human-Gated Only)**:
   - **NEVER** execute `git push`, `git push --force`, `git push --tags`, or `git reset --hard` on shared/remote refs unless explicitly instructed by the user.
   - **NEVER** bypass hooks with `--no-verify`.

---

## 2. Commit Message Specification

Every commit **must** follow **Conventional Commits** with a mandatory scope and traceability trailers:

```text
<type>(<scope>): <imperative summary in English, max 72 chars>

<optional body explaining WHY the change was made, key trade-offs,
 or undocumented MotoGP API quirks discovered. Wrap at 72 chars.>

Journal-Ref: YYYY-MM#NNN
Agent: <agent-identifier>
```

### Header Rules
- **Language**: English only.
- **Mood**: Present imperative tense (`add`, `fix`, `extract`, `document`, `handle` — never `added`, `fixes`, `updating`).
- **Capitalization & punctuation**: Start summary with lowercase; **no trailing period**.
- **Length**: Keep the first line at **<= 72 characters**.
- **Breaking changes**: Append `!` after `(<scope>)` (e.g., `refactor(core)!: replace SessionId with typed newtype`) and add a `BREAKING CHANGE:` footer.

### Allowed Types

| Type | When to Use |
| :--- | :--- |
| `feat` | A new user-facing or library feature (new endpoint, CLI command, TUI view, replay capability) |
| `fix` | A bug fix or crash/parsing resilience fix |
| `docs` | Documentation-only changes (`README.md`, `docs/`, API reference, Rustdoc-only updates) |
| `refactor` | Code restructuring that neither fixes a bug nor adds a feature |
| `test` | Adding or updating unit/integration/snapshot tests or JSON fixtures |
| `perf` | Performance improvements (polling efficiency, rendering latency, memory usage) |
| `chore` | Tooling, agent rules/skills, journal maintenance, dependency updates |
| `ci` | CI/CD workflow configuration |
| `build` | Cargo workspace configuration, build scripts, packaging |
| `style` | Formatting or lint-only changes with zero semantic impact |

### Allowed Scopes

| Scope | Target Area |
| :--- | :--- |
| `api` | `crates/gpterm-api` (HTTP client, DTOs, fixtures, MotoGP Pulselive endpoints) |
| `core` | `crates/gpterm-core` (domain logic, state machine, live engine, alerts) |
| `tui` | `crates/gpterm-tui` (Ratatui views, widgets, themes, charts) |
| `cli` | `crates/gpterm` (Clap CLI parsing, deep-link routing, stdout formatters) |
| `i18n` | Translation catalogs (`en`, `fr`) and localization helpers |
| `cache` | Disk/HTTP cache and offline storage |
| `replay` | Live session JSONL recorder and replay engine |
| `assets` | Official MotoGP color mapping, flags, circuit maps, portrait handling |
| `docs` | `docs/`, `README.md`, ADRs |
| `agents` | `AGENTS.md`, `CLAUDE.md`, `.cursor/`, `.agents/` |
| `ci` | Continuous integration and release automation |
| `workspace` | Root `Cargo.toml`, shared lints, cross-crate changes |

### Mandatory Trailers & Author Identity
- **Git Author / Committer**: Always commit using the repository's default local Git identity (`git config user.name` / `git config user.email`). **NEVER** override the author/committer with `git -c user.name=... -c user.email=...` or `GIT_AUTHOR_*` / `GIT_COMMITTER_*` environment variables.
- `Journal-Ref: YYYY-MM#NNN` — Links the commit directly to the matching entry in `.agents/journal/YYYY-MM.md`.
- `Agent: <agent-identifier>` — Identifies the agent/tool that produced the commit (e.g., `Antigravity`, `Claude Code`, `Cursor`) while keeping the Git commit author consistent with the repository owner.

---

## 3. Examples

### Good Commit
```text
feat(api): add BMW M Award qualifying standings endpoint

Implement GET /results/standings/bmwaward?seasonUuid={season_uuid} with
defensive serde deserialization and recorded 2025 JSON fixture. Verified
with wiremock unit tests covering missing optional rider fields.

Journal-Ref: 2026-12#004
Agent: Antigravity
```

### Bad Commits (Do NOT Do This)
- `update stuff` — Missing type, missing scope, vague summary, missing trailers.
- `feat: Added BMW Award.` — Missing scope, past tense, capitalized, trailing period, missing trailers.
- `fix(api): handle null team color` committed directly to `main` — Violates branch protection!
