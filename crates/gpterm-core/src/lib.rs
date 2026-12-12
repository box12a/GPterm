//! UI-agnostic MotoGP domain engine for GPterm.
//!
//! `gpterm-core` provides domain models, multi-era Grand Prix weekend format detection
//! (historical pre-2023, 2023–2026, and 2027+), official color & flag normalization,
//! OS-standard disk caching, configuration, compile-time checked i18n (`en`/`fr`),
//! navigation routes, and the high-level [`MotoGpService`]—with strictly zero
//! terminal, CLI, or GUI dependencies.

pub mod app;
pub mod assets;
pub mod cache;
pub mod config;
pub mod domain;
pub mod error;
pub mod i18n;
pub mod service;
pub mod trace;

pub use app::{Action, AppEvent, OutputFormat, Route, StandingsKind};
pub use assets::{OfficialColorPair, RgbColor, country_iso2, flag_emoji_from_iso};
pub use cache::{
    AssetCacheLookup, CacheClearReport, CachePolicy, CacheStats, CachedAsset, DiskCache,
};
pub use config::AppConfig;
pub use domain::{
    ChampionshipHistoryEntry, CircuitSpecs, DualTimeDisplay, GridTarget, LiveSessionState,
    NonClassifiedGroup, QualifyingCutoff, TrackWeather, UpcomingSchedule, WeekendFormat,
    classify_rider_group, format_countdown, format_dual_time_at, parse_iso_fixed_offset,
};
pub use error::{CoreError, CoreResult};
pub use i18n::{Locale, TextKey, translate};
pub use service::{
    MotoGpService, extract_circuit_specs, select_active_sport_slot_from_broadcast_events,
    select_latest_event, select_next_upcoming_from_broadcast_events,
};
pub use trace::{RequestSource, RequestTrace, RequestTracer};

/// Returns the default MotoGP Pulselive API base URL configured in `gpterm-api`.
pub fn default_api_base_url() -> &'static str {
    gpterm_api::DEFAULT_BASE_URL
}
