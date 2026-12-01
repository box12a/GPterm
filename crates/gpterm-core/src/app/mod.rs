//! UI-agnostic navigation routes, output formats, and application actions (TEA / Elm-inspired).
//!
//! Shared across the CLI deep-linker, the Ratatui TUI (Milestone 3), and any future GUI/mobile frontend.

use std::path::PathBuf;

use gpterm_api::SeasonYear;
use serde::{Deserialize, Serialize};

use crate::i18n::Locale;

/// Standings table selector shared by CLI subcommands and TUI/GUI routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StandingsKind {
    /// Riders World Championship.
    Riders,
    /// BMW M Award Qualifying Standings.
    BmwAward,
    /// Teams Championship Standings.
    Teams,
    /// Constructors Championship Standings.
    Constructors,
}

/// Output serialization format when operating in `--cli` / stdout mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OutputFormat {
    /// Aligned terminal table with optional official TrueColor ANSI badges.
    #[default]
    Table,
    /// Pretty JSON suitable for scripting and `jq` pipelines.
    Json,
    /// RFC 4180 CSV export.
    Csv,
}

/// Deep-linkable application screen / query route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    /// Default home / dashboard view.
    Dashboard,
    /// Live timing view (optional category filter).
    LiveTiming {
        /// Optional category filter (defaults to MotoGP).
        category: Option<String>,
    },
    /// Championship standings screen (Riders, BMW M Award, Teams, Constructors).
    Standings {
        /// Standings kind to display.
        kind: StandingsKind,
        /// Optional season year (defaults to latest active/completed season).
        season: Option<SeasonYear>,
        /// Optional category filter (defaults to MotoGP).
        category: Option<String>,
    },
    /// Season calendar screen.
    Calendar {
        /// Optional season year.
        season: Option<SeasonYear>,
        /// Whether to include pre-season/post-season test events.
        include_tests: bool,
    },
    /// Single Grand Prix weekend overview (sessions, detected format, starting grid).
    EventDetail {
        /// Optional event code or search query (defaults to live or latest event).
        event_query: Option<String>,
        /// Optional season year.
        season: Option<SeasonYear>,
        /// Optional category filter.
        category: Option<String>,
    },
    /// Single session classification view.
    SessionClassification {
        /// Session short code (e.g., `"FP1"`, `"PR"`, `"Q2"`, `"SQ"`, `"SPR"`, `"RAC"`).
        session_query: String,
        /// Optional parent event code or search query (defaults to live or latest event).
        event_query: Option<String>,
        /// Optional season year.
        season: Option<SeasonYear>,
        /// Optional category filter.
        category: Option<String>,
    },
    /// Official riders roster view.
    Riders {
        /// Optional season year.
        season: Option<SeasonYear>,
        /// Optional category filter.
        category: Option<String>,
    },
    /// Official teams roster view.
    Teams {
        /// Optional season year.
        season: Option<SeasonYear>,
        /// Optional category filter.
        category: Option<String>,
    },
    /// Local JSONL live session replay view (Milestone 4).
    Replay {
        /// Path to the `.jsonl` recording file.
        path: PathBuf,
    },
}

/// High-level user intents processed by the UI-agnostic state machine.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Navigate to a different [`Route`].
    Navigate(Route),
    /// Switch active UI locale (`en` / `fr`).
    SetLocale(Locale),
    /// Adjust anti-spoiler broadcast delay in seconds (`+` or `-`).
    AdjustBroadcastDelay(i16),
    /// Trigger an immediate data refresh bypassing cache TTL.
    Refresh,
    /// Toggle play/pause during local session replay.
    ToggleReplayPause,
    /// Quit the interactive application.
    Quit,
}

/// Asynchronous domain events emitted back to any frontend (TUI or future GUI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent {
    /// New data for the active route finished loading.
    RouteLoaded,
    /// A recoverable error message should be surfaced in the UI status bar.
    Error(String),
}
