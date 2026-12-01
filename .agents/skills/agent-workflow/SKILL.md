---
name: agent-workflow
description: >-
  End-to-end workflow for working on GPterm tasks: startup journal review,
  lightweight Git Flow branching from develop, quality gates, modification
  journaling, Conventional Commits with Journal-Ref trailers, and safe merge
  into develop. Use at the start and end of every GPterm development task or
  when investigating regressions across agent sessions.
---

# GPterm Agent Workflow

Follow this exact procedure for every task in GPterm.

## 1. Pre-Flight (Before Editing Anything)

1. Read [`.agents/journal/LATEST.md`](../../journal/LATEST.md) to inspect recent agent modifications and `Active Issues & Known Gotchas`.
2. Inspect Git state:
   ```bash
   git status
   git branch --show-current
   ```
3. Verify you are **NOT** on `main` (unless explicitly performing a user-approved release or `hotfix/*` branch creation).
4. Ensure you branch from `develop`:
   ```bash
   git checkout develop
   git checkout -b <type>/<scope>-<short-kebab-slug>
   ```
   Examples: `feat/api-bmw-award`, `fix/tui-flag-fallback`, `docs/cli-guide`, `refactor/core-live-buffer`, `chore/ci-freebsd`.

## 2. Investigate Regressions (If Debugging)

If you hit an unexpected bug, failing test, or API breakage:
1. Check `Active Issues & Known Gotchas` in `.agents/journal/LATEST.md`.
2. Search monthly logs: `rg "<file_or_scope>" .agents/journal/`.
3. Inspect the linked Git commit: `git log --grep="YYYY-MM#NNN" -p`.

## 3. Implement & Verify

- Follow [`.agents/rules/rust-engineering.md`](../../rules/rust-engineering.md) (activate `rust-feature-dod` for Rust changes and `motogp-api-discovery` for API work).
- Run all applicable verification commands and capture their results for the journal.

## 4. Update the Modification Journal (Mandatory Before Commit)

1. Check the latest entry number in `.agents/journal/YYYY-MM.md` (create the monthly file if starting a new month at `#001`).
2. Copy the structure from [`.agents/journal/TEMPLATE.md`](../../journal/TEMPLATE.md) and prepend the new entry (`YYYY-MM#NNN`) at the top of `.agents/journal/YYYY-MM.md`.
3. Update `.agents/journal/LATEST.md`: prepend the new entry, keep at most 10 entries, and update `Active Issues & Known Gotchas` if applicable.

## 5. Commit & Merge into `develop`

1. Stage your changes and commit with Conventional Commits + trailers (see [`.agents/rules/commits-and-git.md`](../../rules/commits-and-git.md)):
   ```bash
   git add <files>
   git commit -m "<type>(<scope>): <imperative summary in English>" \
     -m "<why this change was made>" \
     -m "Journal-Ref: YYYY-MM#NNN" \
     -m "Agent: <agent-name>"
   ```
2. Once the entire task is complete and verified, merge into `develop` preserving feature history and delete the local working branch:
   ```bash
   git checkout develop
   git merge --no-ff <working-branch> -m "merge(develop): integrate <working-branch>"
   git branch -d <working-branch>
   ```
3. **NEVER** commit directly to `main`, **NEVER** merge into `main`, and **NEVER** run `git push` without explicit user permission.
