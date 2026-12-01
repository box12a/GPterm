# GPterm — Claude Code Instructions

This repository maintains a single source of truth for all AI agents in [`AGENTS.md`](AGENTS.md) and the [`.agents/`](.agents/) directory.

**Mandatory startup steps before making any changes:**
1. Read [`AGENTS.md`](AGENTS.md) completely and treat all rules inside as binding.
2. Read [`.agents/journal/LATEST.md`](.agents/journal/LATEST.md) to review recent changes and active issues.
3. Follow the detailed rules in `.agents/rules/` (`commits-and-git.md`, `journal-protocol.md`, `rust-engineering.md`) and consult `.agents/context/` (`product-spec.md`, `architecture.md`, `api-reference.md`) as needed.
4. Use the step-by-step runbooks in `.agents/skills/` (`agent-workflow`, `motogp-api-discovery`, `rust-feature-dod`).

Do not duplicate or override instructions here; update `AGENTS.md` or `.agents/` instead so every agent stays aligned.
