//! UI-agnostic MotoGP domain models cleanly decoupled from raw Pulselive API DTOs.

pub mod format;

use gpterm_api::{
    CategoryUuid, EventUuid, RiderUuid, SeasonUuid, SeasonYear, SessionKind, SessionUuid, TeamUuid,
};
use serde::{Deserialize, Serialize};

use crate::assets::OfficialColorPair;
pub use format::{GridTarget, QualifyingCutoff, WeekendFormat};

/// Championship season domain summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Season {
    /// Results API season UUID.
    pub id: SeasonUuid,
    /// Calendar year.
    pub year: SeasonYear,
    /// Whether this is marked as the current season by MotoGP.
    pub is_current: bool,
}

/// Championship category domain summary (bridges Results & Broadcast via `legacy_id`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    /// Results API category UUID.
    pub id: CategoryUuid,
    /// Clean display name (e.g., `"MotoGP™"`).
    pub name: String,
    /// Numeric legacy/timing ID shared across APIs (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
    pub legacy_id: Option<u32>,
}

/// Calendar event (Grand Prix or official test).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventSummary {
    /// Results API event UUID.
    pub id: EventUuid,
    /// Optional Broadcast API event UUID (`toad_api_uuid`).
    pub broadcast_id: Option<EventUuid>,
    /// Short three-letter code (e.g., `"THA"`, `"VAL"`).
    pub short_name: String,
    /// Official event name.
    pub name: String,
    /// Circuit display name.
    pub circuit_name: String,
    /// Country name.
    pub country_name: String,
    /// Country ISO code (`ES`, `TH`, etc.).
    pub country_iso: Option<String>,
    /// Unicode flag emoji derived from ISO code.
    pub flag_emoji: Option<String>,
    /// Start date (`YYYY-MM-DD`).
    pub date_start: Option<String>,
    /// End date (`YYYY-MM-DD`).
    pub date_end: Option<String>,
    /// Whether this event is an official test.
    pub is_test: bool,
    /// Event status (`FINISHED`, `NOT-STARTED`, `LIVE`).
    pub status: Option<String>,
}

/// Structured track and ambient weather snapshot returned by MotoGP Pulselive sessions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackWeather {
    /// Track surface condition (e.g., `"Dry"`, `"Wet"`, `"Damp"`).
    pub track: Option<String>,
    /// Sky/weather description (e.g., `"Clear"`, `"Partly-Cloudy"`, `"Cloudy"`, `"Rain"`).
    pub weather: Option<String>,
    /// Ambient air temperature (e.g., `"36°C"`).
    pub air_temp: Option<String>,
    /// Track asphalt temperature (e.g., `"50°C"`).
    pub ground_temp: Option<String>,
    /// Relative humidity (e.g., `"41%"`).
    pub humidity: Option<String>,
}

impl TrackWeather {
    /// Returns `true` when none of the weather fields hold meaningful data.
    pub fn is_empty(&self) -> bool {
        self.track.is_none()
            && self.weather.is_none()
            && self.air_temp.is_none()
            && self.ground_temp.is_none()
            && self.humidity.is_none()
    }

    /// Returns a compact Unicode weather icon corresponding to `weather` / `track`.
    pub fn icon(&self) -> &'static str {
        let sky = self
            .weather
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let track = self
            .track
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if sky.contains("storm") || sky.contains("thunder") {
            "⛈️"
        } else if sky.contains("rain") || sky.contains("shower") || track.contains("wet") {
            "🌧️"
        } else if sky.contains("partly") {
            "⛅"
        } else if sky.contains("cloud") || sky.contains("overcast") {
            "☁️"
        } else if sky.contains("clear") || sky.contains("sun") {
            "☀️"
        } else {
            "🌡️"
        }
    }

    /// Formats a concise one-line summary (e.g., `"⛅ Partly-Cloudy • Dry • Air 36° • Track 50° • 41%"`).
    pub fn compact_summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(w) = &self.weather {
            parts.push(format!("{} {w}", self.icon()));
        }
        if let Some(t) = &self.track {
            parts.push(t.clone());
        }
        if let Some(a) = &self.air_temp {
            parts.push(format!("Air {a}"));
        }
        if let Some(g) = &self.ground_temp {
            parts.push(format!("Track {g}"));
        }
        if let Some(h) = &self.humidity {
            parts.push(h.clone());
        }
        parts.join(" • ")
    }
}

/// Track session summary within a Grand Prix weekend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    /// Session UUID.
    pub id: SessionUuid,
    /// Formatted short label (e.g., `"FP1"`, `"PR"`, `"SQ"`, `"Q1"`, `"Q2"`, `"SPR"`, `"SL"`, `"RAC"`).
    pub short_label: String,
    /// Raw API type code.
    pub raw_type: String,
    /// Optional session sequence number.
    pub number: Option<u32>,
    /// Open normalized session kind.
    pub kind: SessionKind,
    /// Session status.
    pub status: Option<String>,
    /// ISO-8601 session timestamp.
    pub date: Option<String>,
    /// Compact track/weather summary (e.g., `"Dry / Clear (36º)"`).
    pub conditions: Option<String>,
    /// Structured weather & track temperature snapshot when provided by the API.
    pub weather: Option<TrackWeather>,
    /// Optional qualifying cutoff applicable to this session under the event's [`WeekendFormat`].
    pub qualifying_cutoff: Option<QualifyingCutoff>,
    /// Which starting grid this session sets, if it is a qualifying session.
    pub grid_target: Option<GridTarget>,
}

/// Starting grid row for an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridEntry {
    /// Grid position (`1` = pole).
    pub position: u32,
    /// Rider full name.
    pub rider_name: String,
    /// Rider nationality ISO code.
    pub country_iso: Option<String>,
    /// Unicode flag emoji.
    pub flag_emoji: Option<String>,
    /// Team name.
    pub team_name: Option<String>,
    /// Qualifying lap time string.
    pub qualifying_time: Option<String>,
    /// Official team/rider colors (enriched from Broadcast API when available).
    pub color: Option<OfficialColorPair>,
}

/// Detailed view of a single Grand Prix weekend, its detected format, sessions, and starting grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventDetail {
    /// Season year.
    pub season_year: SeasonYear,
    /// Category display name.
    pub category_name: String,
    /// Event summary metadata.
    pub event: EventSummary,
    /// Dynamically detected multi-era weekend format (pre-2023, 2023–2026, 2027+, etc.).
    pub weekend_format: WeekendFormat,
    /// Chronological sessions returned by the API.
    pub sessions: Vec<SessionSummary>,
    /// Starting grid (empty if not yet published or test event).
    pub starting_grid: Vec<GridEntry>,
    /// Official flag image URL from Broadcast API when available.
    pub flag_image_url: Option<String>,
    /// Official circuit layout image URL (SVG or PNG) from Broadcast API when available.
    pub circuit_image_url: Option<String>,
}

/// Single row in a session classification (Race, Sprint, Practice, Qualifying, or Test).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassificationRow {
    /// Position (`None` for unclassified / DNF).
    pub position: Option<u32>,
    /// Racing number.
    pub rider_number: Option<u32>,
    /// Rider full name.
    pub rider_name: String,
    /// Rider country ISO code.
    pub country_iso: Option<String>,
    /// Unicode flag emoji.
    pub flag_emoji: Option<String>,
    /// Team name.
    pub team_name: Option<String>,
    /// Constructor / bike name.
    pub constructor_name: Option<String>,
    /// Best lap time (practice/qualifying) or total race time (race/sprint).
    pub time_or_best_lap: Option<String>,
    /// Gap to session leader.
    pub gap_first: Option<String>,
    /// Total laps completed.
    pub total_laps: Option<u32>,
    /// Top speed or average speed in km/h.
    pub speed_kmh: Option<f64>,
    /// Points awarded (race/sprint).
    pub points: Option<f64>,
    /// Classification status (`INSTND`, `NC`, `DNF`, `DNS`, etc.).
    pub status: Option<String>,
    /// Enriched official MotoGP team/rider color pair.
    pub color: Option<OfficialColorPair>,
}

/// Whether a classification speed column reports race average speed or practice/qualifying top speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpeedKind {
    /// Average race/sprint speed in km/h (`average_speed`).
    Average,
    /// Maximum speed trap reading in km/h (`top_speed`).
    Top,
}

/// Normalizes internal MotoGP Pulselive classification status codes into compact official labels
/// (`CL`, `DNF`, `DNS`, `DSQ`, `NC`).
pub fn normalize_classification_status(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let upper = trimmed.to_ascii_uppercase();
    let normalized = match upper.as_str() {
        "INSTND" | "CL" | "FINISHED" => "CL",
        "OUTSTND" | "NOTFINISHFIRST" | "RET" | "DNF" | "CRASH" | "NOTFINISHED" => "DNF",
        "DNS" | "NOTSTARTED" | "DIDNOTSTART" => "DNS",
        "DSQ" | "EX" | "EXCLUDED" | "DISQUALIFIED" => "DSQ",
        "NC" | "NOTCLASSIFIED" => "NC",
        _ => return Some(upper),
    };
    Some(normalized.to_owned())
}

/// Complete session classification domain result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionClassification {
    /// Season year.
    pub season_year: SeasonYear,
    /// Category name.
    pub category_name: String,
    /// Event display name.
    pub event_name: String,
    /// Session summary (including kind & qualifying cutoff if applicable).
    pub session: SessionSummary,
    /// Detected weekend format for context.
    pub weekend_format: WeekendFormat,
    /// Whether `speed_kmh` values represent average race speed or top speed trap readings.
    pub speed_kind: SpeedKind,
    /// Ordered classification rows.
    pub rows: Vec<ClassificationRow>,
    /// Direct URL to the official Classification PDF if available.
    pub pdf_url: Option<String>,
}

/// Single row in the World Championship Rider Standings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RiderStandingRow {
    /// Championship position.
    pub position: u32,
    /// Racing number.
    pub rider_number: Option<u32>,
    /// Rider full name.
    pub rider_name: String,
    /// Country ISO code.
    pub country_iso: Option<String>,
    /// Unicode flag emoji.
    pub flag_emoji: Option<String>,
    /// Team name.
    pub team_name: Option<String>,
    /// Constructor name.
    pub constructor_name: Option<String>,
    /// Total championship points.
    pub points: f64,
    /// Grand Prix wins.
    pub race_wins: u32,
    /// Grand Prix podiums.
    pub podiums: u32,
    /// Tissot Sprint wins.
    pub sprint_wins: u32,
    /// Enriched official MotoGP team color pair.
    pub color: Option<OfficialColorPair>,
}

/// Riders Championship Standings result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RiderStandings {
    /// Season year.
    pub season_year: SeasonYear,
    /// Category display name.
    pub category_name: String,
    /// Ordered standings rows.
    pub rows: Vec<RiderStandingRow>,
    /// Official PDF report URL when available.
    pub pdf_url: Option<String>,
}

/// Single row in the BMW M Award Qualifying Standings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BmwAwardRow {
    /// BMW M Award rank.
    pub position: u32,
    /// Racing number.
    pub rider_number: Option<u32>,
    /// Rider full name.
    pub rider_name: String,
    /// Country ISO code.
    pub country_iso: Option<String>,
    /// Unicode flag emoji.
    pub flag_emoji: Option<String>,
    /// Team name.
    pub team_name: Option<String>,
    /// Constructor name.
    pub constructor_name: Option<String>,
    /// Total qualifying points.
    pub points: f64,
    /// Enriched official MotoGP team color pair.
    pub color: Option<OfficialColorPair>,
}

/// BMW M Award Qualifying Standings result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BmwAwardStandings {
    /// Season year.
    pub season_year: SeasonYear,
    /// Ordered qualifying standings rows.
    pub rows: Vec<BmwAwardRow>,
    /// Official PDF URL when available.
    pub pdf_url: Option<String>,
}

/// Single row in Teams or Constructors championship standings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupStandingRow {
    /// Standing position.
    pub position: u32,
    /// Team or constructor display name.
    pub name: String,
    /// Associated constructor (for teams) or rider count hint.
    pub subtitle: Option<String>,
    /// Aggregated points.
    pub points: f64,
    /// Grand Prix wins.
    pub race_wins: u32,
    /// Sprint wins.
    pub sprint_wins: u32,
    /// Enriched official color pair.
    pub color: Option<OfficialColorPair>,
}

/// Teams or Constructors Standings result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupStandings {
    /// Season year.
    pub season_year: SeasonYear,
    /// Category display name.
    pub category_name: String,
    /// Whether this table was derived/aggregated in `gpterm-core` from rider standings.
    pub is_derived: bool,
    /// Ordered standing rows.
    pub rows: Vec<GroupStandingRow>,
    /// Reference to the official World Standings PDF/XML when available.
    pub pdf_url: Option<String>,
}

/// Rider profile from Broadcast API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiderProfile {
    /// Broadcast rider UUID.
    pub id: Option<RiderUuid>,
    /// Full name.
    pub full_name: String,
    /// Racing number.
    pub number: Option<u32>,
    /// Country ISO code.
    pub country_iso: Option<String>,
    /// Unicode flag emoji.
    pub flag_emoji: Option<String>,
    /// Official flag SVG URL.
    pub flag_url: Option<String>,
    /// Category name.
    pub category_name: Option<String>,
    /// Team name.
    pub team_name: Option<String>,
    /// Constructor name.
    pub constructor_name: Option<String>,
    /// Official team color pair.
    pub color: Option<OfficialColorPair>,
    /// Official portrait/profile image URL.
    pub portrait_url: Option<String>,
}

/// Team profile from Broadcast API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamProfile {
    /// Broadcast team UUID.
    pub id: Option<TeamUuid>,
    /// Team name.
    pub name: String,
    /// Constructor name.
    pub constructor_name: Option<String>,
    /// Team type (`Official`, `Independent`).
    pub team_type: Option<String>,
    /// Official MotoGP hex color pair.
    pub color: Option<OfficialColorPair>,
    /// Rider names on the roster.
    pub rider_names: Vec<String>,
    /// Team picture / banner URL.
    pub picture_url: Option<String>,
}

/// Live timing rider row normalized with official colors and flags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveRiderRow {
    /// Order / position.
    pub position: Option<u32>,
    /// Racing number.
    pub rider_number: String,
    /// Rider display name.
    pub rider_name: String,
    /// Nationality code (e.g., `"FRA"`).
    pub nation: Option<String>,
    /// Unicode flag emoji.
    pub flag_emoji: Option<String>,
    /// Team name.
    pub team_name: Option<String>,
    /// Bike/constructor name.
    pub bike_name: Option<String>,
    /// Best lap time string.
    pub best_lap: Option<String>,
    /// Last lap time string.
    pub last_lap: Option<String>,
    /// Total laps completed.
    pub laps: Option<u32>,
    /// Gap to first.
    pub gap_first: Option<String>,
    /// Gap to previous rider.
    pub gap_prev: Option<String>,
    /// Classification status (`CL`, `NC`, `DNF`, etc.).
    pub status: Option<String>,
    /// Whether the rider is currently in pit lane.
    pub on_pit: bool,
    /// Official MotoGP team/rider color pair.
    pub color: Option<OfficialColorPair>,
}

/// Live timing snapshot domain model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveTimingSnapshot {
    /// Category name (e.g., `"MotoGP"`).
    pub category: String,
    /// Event title (e.g., `"VALENCIA TEST"`).
    pub event_name: String,
    /// Circuit display name.
    pub circuit_name: String,
    /// Session shortname (e.g., `"FP2"`, `"SQ"`, `"RAC"`).
    pub session_shortname: String,
    /// Open normalized session kind.
    pub session_kind: SessionKind,
    /// Whether the session is currently live.
    pub is_live: bool,
    /// Raw session status code (`"S"`, `"F"`, `"R"`, etc.).
    pub status_code: Option<String>,
    /// Formatted date/time header from Timing Gateway.
    pub date_formatted: Option<String>,
    /// Remaining clock or laps string.
    pub remaining: Option<String>,
    /// Country ISO code (from embedded event circuit).
    pub country_iso: Option<String>,
    /// Unicode flag emoji for the host circuit.
    pub flag_emoji: Option<String>,
    /// Official circuit layout image URL when present.
    pub circuit_asset_url: Option<String>,
    /// Ordered rider rows.
    pub riders: Vec<LiveRiderRow>,
}
