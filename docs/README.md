# GPterm Documentation

Welcome to the GPterm documentation hub. All technical documentation is maintained in English alongside the codebase.

## Architecture & Design Decisions

- [Architecture Blueprint](../.agents/context/architecture.md) — Cargo workspace layout, crate dependency boundaries, UI-agnostic state machine, caching, and roadmap milestones.
- [Product Specification](../.agents/context/product-spec.md) — Functional scope, CLI/TUI deep-linking contract, MotoGP visual identity rules, motorsport power features, and i18n.
- [ADR-0001: Modular Workspace Architecture & Core Technical Choices](adr/0001-modular-workspace-architecture.md)
- [ADR-0002: Multi-Era Grand Prix Weekend Format Abstraction](adr/0002-multi-era-weekend-formats.md)

## MotoGP Pulselive API

- [MotoGP Pulselive API Reference](../.agents/context/api-reference.md) — Living registry of Results API, Broadcast API, Timing Gateway, and Media/Asset endpoints, including newly discovered undocumented endpoints.

## Engineering Standards & Agent Governance

- [AGENTS.md](../AGENTS.md) — Master governance file for all AI agents and contributors.
- [Git Flow & Commit Conventions](../.agents/rules/commits-and-git.md)
- [Rust Engineering & Naming Conventions](../.agents/rules/rust-engineering.md)
- [Agent Modification Journal Protocol](../.agents/rules/journal-protocol.md)

## User Guides

- [TUI Guide](tui-guide.md) — Interactive Ratatui views, keyboard shortcuts, CLI deep-linking, Track Weather, and Kitty/Sixel/iTerm2/Halfblocks image rendering.
- [CLI Reference](cli-reference.md) — Subcommands, global flags (`--cli`, `--json`, `--format`, `--lang`, `--offline`, `--refresh`), piping, and `config.toml`.
