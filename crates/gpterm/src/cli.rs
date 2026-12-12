//! Command-line argument parsing (`clap`) and deep-link `Route` mapping for `gpterm`.

use clap::{Args, Parser, Subcommand, ValueEnum};
use gpterm_api::SeasonYear;
use gpterm_core::{CachePolicy, Locale, OutputFormat, Route, StandingsKind};

/// Cross-platform MotoGP Live Timing, Results, and Broadcast TUI & CLI.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Parser)]
#[command(
    name = "gpterm",
    version,
    about = "Cross-platform MotoGP Live Timing, Results, and Broadcast TUI & CLI",
    long_about = "Follow MotoGP championships live and explore seasons, standings (including BMW M Award), calendars, circuits, and teams.\n\nSubcommands deep-link into the interactive TUI by default; pass --cli, --json, or --format to emit output directly to stdout."
)]
pub struct Cli {
    /// Print directly to stdout instead of launching the interactive TUI.
    #[arg(long, global = true)]
    pub cli: bool,

    /// Emit JSON directly to stdout (shorthand for `--cli --format json`).
    #[arg(long, global = true)]
    pub json: bool,

    /// Stdout format for `--cli` mode (`table`, `json`, `csv`).
    #[arg(long, value_enum, global = true)]
    pub format: Option<CliFormat>,

    /// Interface language override (`en` or `fr`).
    #[arg(long, value_name = "LANG", global = true)]
    pub lang: Option<Locale>,

    /// Operate strictly from the local disk cache without network calls.
    #[arg(long, global = true, conflicts_with = "refresh")]
    pub offline: bool,

    /// Bypass disk cache reads and force a fresh fetch from the MotoGP API (startup fetch in TUI mode).
    #[arg(long, global = true)]
    pub refresh: bool,

    /// Disable ANSI official color output (also respects `NO_COLOR`).
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Disable terminal image rendering in TUI views.
    #[arg(long, global = true)]
    pub no_images: bool,

    /// Render ASCII ISO country codes (`[ES]`, `[FR]`) instead of Unicode flag emojis in the TUI.
    #[arg(long, global = true)]
    pub ascii_flags: bool,

    /// Disable mouse click and scroll capture in the TUI (enables direct terminal text selection without holding Shift).
    #[arg(long, global = true)]
    pub no_mouse: bool,

    /// Enable Developer Mode: show live API & cache requests in the TUI drawer (or on `stderr` in `--cli` mode).
    #[arg(long = "dev", global = true)]
    pub dev_mode: bool,

    /// Target subcommand (omitting launches the default dashboard/live view).
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// CLI output format flag wrapper for `clap`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliFormat {
    /// Aligned terminal table with optional official TrueColor ANSI colors.
    Table,
    /// Structured JSON for scripting and `jq`.
    Json,
    /// RFC 4180 CSV export.
    Csv,
}

impl From<CliFormat> for OutputFormat {
    fn from(value: CliFormat) -> Self {
        match value {
            CliFormat::Table => Self::Table,
            CliFormat::Json => Self::Json,
            CliFormat::Csv => Self::Csv,
        }
    }
}

/// Top-level `gpterm` subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// View the live timing feed (Practice, Qualifying, Sprint, WarmUp, Race, Tests).
    Live {
        /// Optional championship category filter (default: MotoGP).
        #[arg(long)]
        category: Option<String>,
    },

    /// View championship standings (Riders, BMW M Award, Teams, Constructors).
    Standings {
        /// Standings table to query.
        #[command(subcommand)]
        kind: StandingsCommand,
    },

    /// View the season calendar (Grands Prix and optional official tests).
    Calendar {
        /// Season year (defaults to current season).
        #[arg(long)]
        season: Option<u16>,
        /// Include pre-season and post-season official tests.
        #[arg(long)]
        tests: bool,
    },

    /// Inspect a Grand Prix weekend (detected format, sessions, starting grid).
    Event {
        /// Optional event short code or search term (defaults to live or latest event).
        event: Option<String>,
        /// Season year (defaults to current season).
        #[arg(long)]
        season: Option<u16>,
        /// Championship category (default: MotoGP).
        #[arg(long)]
        category: Option<String>,
    },

    /// Inspect a session classification (FP1, PR, Q1, Q2, SQ, SPR, WUP, RAC, etc.).
    Session {
        /// Session short code (e.g., `FP1`, `PR`, `Q2`, `SQ`, `SPR`, `RAC`).
        session: String,
        /// Optional parent Grand Prix code or name (defaults to live or latest event).
        #[arg(long)]
        event: Option<String>,
        /// Season year (defaults to current season).
        #[arg(long)]
        season: Option<u16>,
        /// Championship category (default: MotoGP).
        #[arg(long)]
        category: Option<String>,
    },

    /// List official riders with nationalities, teams, and official colors.
    Riders {
        /// Season year (defaults to current season).
        #[arg(long)]
        season: Option<u16>,
        /// Optional category filter (e.g., `motogp`, `moto2`, `moto3`).
        #[arg(long)]
        category: Option<String>,
    },

    /// List official teams with official MotoGP colors and rosters.
    Teams {
        /// Season year (defaults to current season).
        #[arg(long)]
        season: Option<u16>,
        /// Championship category (default: MotoGP).
        #[arg(long)]
        category: Option<String>,
    },

    /// Inspect or clear the local disk cache.
    Cache {
        /// Cache maintenance action.
        #[command(subcommand)]
        action: CacheCommand,
    },
}

/// Shared season + category query options for standings subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub struct SeasonCategoryArgs {
    /// Season year (defaults to current season).
    #[arg(long)]
    pub season: Option<u16>,
    /// Championship category (default: MotoGP).
    #[arg(long)]
    pub category: Option<String>,
}

/// Standings subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum StandingsCommand {
    /// Riders World Championship standings.
    Riders(SeasonCategoryArgs),
    /// BMW M Award (MotoGP Qualifying Standings).
    Bmw {
        /// Season year (defaults to current season).
        #[arg(long)]
        season: Option<u16>,
    },
    /// Teams Championship standings.
    Teams(SeasonCategoryArgs),
    /// Constructors Championship standings.
    Constructors(SeasonCategoryArgs),
}

/// Disk cache management subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum CacheCommand {
    /// Show cache directory path, entry count, and disk usage.
    Info,
    /// Delete all cached API responses from disk.
    Clear,
}

impl Cli {
    /// Resolves the requested stdout [`OutputFormat`].
    pub fn output_format(&self) -> OutputFormat {
        if self.json {
            OutputFormat::Json
        } else {
            self.format.map_or(OutputFormat::Table, OutputFormat::from)
        }
    }

    /// Returns `true` when the invocation explicitly targets direct stdout mode or runs non-interactively.
    pub fn is_explicit_cli_mode(&self, is_stdout_tty: bool) -> bool {
        self.cli
            || self.json
            || self.format.is_some()
            || !is_stdout_tty
            || matches!(self.command, Some(Command::Cache { .. }))
    }

    /// Resolves the [`CachePolicy`] from `--offline` and `--refresh`.
    pub const fn cache_policy(&self) -> CachePolicy {
        if self.offline {
            CachePolicy::OfflineOnly
        } else if self.refresh {
            CachePolicy::ForceRefresh
        } else {
            CachePolicy::Normal
        }
    }

    /// Returns whether ANSI official colors should be emitted on stdout.
    pub fn use_ansi_colors(&self, is_stdout_tty: bool, config_enabled: bool) -> bool {
        if self.no_color || !is_stdout_tty || !config_enabled {
            return false;
        }
        std::env::var_os("NO_COLOR").is_none()
    }

    /// Maps the parsed CLI command into a UI-agnostic deep-link [`Route`].
    ///
    /// Returns `None` for non-navigation administrative commands (`cache info|clear`).
    pub fn to_route(&self) -> Option<Route> {
        let Some(command) = &self.command else {
            return Some(Route::Dashboard);
        };

        match command {
            Command::Live { category } => Some(Route::LiveTiming {
                category: category.clone(),
            }),
            Command::Standings { kind } => match kind {
                StandingsCommand::Riders(args) => Some(Route::Standings {
                    kind: StandingsKind::Riders,
                    season: args.season.map(SeasonYear::new),
                    category: args.category.clone(),
                }),
                StandingsCommand::Bmw { season } => Some(Route::Standings {
                    kind: StandingsKind::BmwAward,
                    season: season.map(SeasonYear::new),
                    category: None,
                }),
                StandingsCommand::Teams(args) => Some(Route::Standings {
                    kind: StandingsKind::Teams,
                    season: args.season.map(SeasonYear::new),
                    category: args.category.clone(),
                }),
                StandingsCommand::Constructors(args) => Some(Route::Standings {
                    kind: StandingsKind::Constructors,
                    season: args.season.map(SeasonYear::new),
                    category: args.category.clone(),
                }),
            },
            Command::Calendar { season, tests } => Some(Route::Calendar {
                season: season.map(SeasonYear::new),
                include_tests: *tests,
            }),
            Command::Event {
                event,
                season,
                category,
            } => Some(Route::EventDetail {
                event_query: event.clone(),
                season: season.map(SeasonYear::new),
                category: category.clone(),
            }),
            Command::Session {
                session,
                event,
                season,
                category,
            } => Some(Route::SessionClassification {
                session_query: session.clone(),
                event_query: event.clone(),
                season: season.map(SeasonYear::new),
                category: category.clone(),
            }),
            Command::Riders { season, category } => Some(Route::Riders {
                season: season.map(SeasonYear::new),
                category: category.clone(),
            }),
            Command::Teams { season, category } => Some(Route::Teams {
                season: season.map(SeasonYear::new),
                category: category.clone(),
            }),
            Command::Cache { .. } => None,
        }
    }
}
