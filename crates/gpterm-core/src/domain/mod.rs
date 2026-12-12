//! UI-agnostic MotoGP domain models cleanly decoupled from raw Pulselive API DTOs.

pub mod format;

use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use gpterm_api::{
    CategoryUuid, EventUuid, RiderUuid, SeasonUuid, SeasonYear, SessionKind, SessionUuid, TeamUuid,
};
use serde::{Deserialize, Serialize};

use crate::assets::OfficialColorPair;
use crate::i18n::{Locale, TextKey};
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
    /// Participating categories enriched from Broadcast API when available (especially useful for Tests).
    #[serde(default)]
    pub categories: Vec<String>,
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
    /// ISO-8601 session timestamp from Results API (note: Pulselive mislabels track local time with `+00:00`).
    pub date: Option<String>,
    /// True timezone-aware ISO-8601 session start timestamp enriched from Broadcast `/events/{id}` (`broadcasts[].date_start`).
    #[serde(default)]
    pub broadcast_start_iso: Option<String>,
    /// Compact track/weather summary (e.g., `"Dry / Clear (36º)"`).
    pub conditions: Option<String>,
    /// Structured weather & track temperature snapshot when provided by the API.
    pub weather: Option<TrackWeather>,
    /// Optional qualifying cutoff applicable to this session under the event's [`WeekendFormat`].
    pub qualifying_cutoff: Option<QualifyingCutoff>,
    /// Which starting grid this session sets, if it is a qualifying session.
    pub grid_target: Option<GridTarget>,
}

impl SessionSummary {
    /// Returns both the client's local time and the circuit's local time when enriched from
    /// Broadcast schedule metadata (`broadcast_start_iso`).
    pub fn dual_start_time_at(&self, now: DateTime<Utc>) -> Option<DualTimeDisplay> {
        format_dual_time_at(self.broadcast_start_iso.as_deref()?, now)
    }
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

/// Technical circuit specifications extracted from the Broadcast API's active track configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CircuitSpecs {
    /// Track length in meters (e.g., `4657`).
    pub length_m: Option<u32>,
    /// Track width in meters (e.g., `12`).
    pub width_m: Option<u32>,
    /// Longest straight in meters (e.g., `1047`).
    pub longest_straight_m: Option<u32>,
    /// Number of left corners.
    pub left_corners: Option<u8>,
    /// Number of right corners.
    pub right_corners: Option<u8>,
    /// Construction year when provided.
    pub constructed: Option<u16>,
}

impl CircuitSpecs {
    /// Returns `true` when no technical specifications are populated.
    pub const fn is_empty(&self) -> bool {
        self.length_m.is_none()
            && self.width_m.is_none()
            && self.longest_straight_m.is_none()
            && self.left_corners.is_none()
            && self.right_corners.is_none()
    }

    /// Returns total corners (`left + right`) when both counts are available.
    pub fn total_corners(&self) -> Option<u8> {
        Some(self.left_corners?.saturating_add(self.right_corners?))
    }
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
    /// Official circuit technical specifications (length, corners, straight, width) when available.
    #[serde(default)]
    pub circuit_specs: Option<CircuitSpecs>,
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

/// Non-classified rider grouping used to visually separate riders who did not finish or were not
/// classified below classified riders in session classifications and live timing towers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NonClassifiedGroup {
    /// Did Not Finish (`DNF`, `RET`, `CRASH`, `OUTSTND`, `NOTFINISHFIRST`).
    Dnf,
    /// Not Classified (`NC`, `NOTCLASSIFIED`, or unclassified rider with `position: None`).
    NotClassified,
    /// Did Not Start (`DNS`, `NOTSTARTED`, `DIDNOTSTART`).
    Dns,
    /// Disqualified (`DSQ`, `EX`, `EXCLUDED`, `DISQUALIFIED`).
    Dsq,
}

impl NonClassifiedGroup {
    /// Ordered sequence of non-classified groups for consistent display.
    pub const ALL: [Self; 4] = [Self::Dnf, Self::NotClassified, Self::Dns, Self::Dsq];

    /// Localized [`TextKey`] for the group's section header.
    pub const fn header_key(self) -> TextKey {
        match self {
            Self::Dnf => TextKey::GroupDnfHeader,
            Self::NotClassified => TextKey::GroupNcHeader,
            Self::Dns => TextKey::GroupDnsHeader,
            Self::Dsq => TextKey::GroupDsqHeader,
        }
    }
}

/// Classifies a rider row into `None` (classified) or `Some(NonClassifiedGroup)` based on
/// its position and normalized status code.
pub fn classify_rider_group(
    position: Option<u32>,
    status: Option<&str>,
) -> Option<NonClassifiedGroup> {
    let norm = normalize_classification_status(status);
    match norm.as_deref() {
        Some("DNF") => return Some(NonClassifiedGroup::Dnf),
        Some("DNS") => return Some(NonClassifiedGroup::Dns),
        Some("DSQ") => return Some(NonClassifiedGroup::Dsq),
        Some("NC") => return Some(NonClassifiedGroup::NotClassified),
        _ => {}
    }
    if position.is_none() {
        Some(NonClassifiedGroup::NotClassified)
    } else {
        None
    }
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
    /// `true` when the upstream MotoGP API blocked this standings query (HTTP `424`).
    #[serde(default)]
    pub api_blocked: bool,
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
    /// `true` when the upstream MotoGP API blocked this standings query (HTTP `424`).
    #[serde(default)]
    pub api_blocked: bool,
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
    /// `true` when the upstream MotoGP API blocked the underlying standings query (HTTP `424`).
    #[serde(default)]
    pub api_blocked: bool,
}

/// Rider profile from Broadcast API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiderProfile {
    /// Broadcast rider UUID.
    pub id: Option<RiderUuid>,
    /// Legacy numeric rider ID used for `/riders/{legacyId}/statistics`.
    #[serde(default)]
    pub legacy_id: Option<u64>,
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
    /// Broadcast numeric team ID (preserved across minor sponsor renames when Pulselive keeps the team entry).
    #[serde(default)]
    pub legacy_id: Option<u32>,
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

/// Single historical championship season finish for a rider or team.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChampionshipHistoryEntry {
    /// Championship season year (e.g., `2026`, `2025`, `2021`).
    pub season_year: SeasonYear,
    /// Human-readable championship category name (e.g., `"MotoGP™"`, `"Moto2™"`, `"Moto3™"`).
    pub category_name: String,
    /// Normalized category query slug for Standings deep-linking (e.g., `"motogp"`, `"moto2"`, `"moto3"`).
    pub category_slug: String,
    /// Final championship position (`None` when unranked / `NC`).
    pub position: Option<u32>,
    /// Total championship points scored in that season.
    pub points: f64,
    /// Optional constructor / bike manufacturer for that season.
    pub constructor_name: Option<String>,
    /// Grand Prix starts recorded in that season (when available).
    pub starts: Option<u32>,
    /// Grand Prix race victories in that season.
    pub wins: u32,
    /// Historical entity display name matched in that season's standings (e.g., prior sponsor team name).
    #[serde(default)]
    pub matched_name: Option<String>,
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
    /// Lap number on which the best lap time was set (when > 0).
    #[serde(default)]
    pub best_lap_num: Option<u32>,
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
    /// Raw live track status code from Timing Gateway (`"B"` in pit/box, `"O"` on track).
    #[serde(default)]
    pub track_status: Option<String>,
    /// Whether the rider is currently in pit lane.
    pub on_pit: bool,
    /// Official MotoGP team/rider color pair.
    pub color: Option<OfficialColorPair>,
}

/// Next scheduled track session (across all championship categories) or next upcoming event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpcomingSchedule {
    /// `true` when this slot belongs to a future event different from the current live event.
    pub is_next_event: bool,
    /// Official event display name (e.g., `"PT Grand Prix of Thailand"`).
    pub event_name: String,
    /// Optional three-letter event code (e.g., `"THA"`).
    pub event_short_name: Option<String>,
    /// Optional host country ISO code (e.g., `"MY"`, `"TH"`).
    pub country_iso: Option<String>,
    /// Optional Unicode flag emoji for the host country.
    pub flag_emoji: Option<String>,
    /// Optional circuit display name (e.g., `"Petronas Sepang International Circuit"`).
    pub circuit_name: Option<String>,
    /// Participating categories for this event (especially useful for official Tests).
    #[serde(default)]
    pub event_categories: Vec<String>,
    /// Optional championship category name across all classes (e.g., `"Moto3"`, `"Moto2"`, `"MotoGP"`).
    pub category_name: Option<String>,
    /// Optional track session label (e.g., `"FP1"`, `"PR"`, `"Q1"`, `"SPR"`, `"RAC"`).
    pub session_label: Option<String>,
    /// ISO-8601 start timestamp (with offset or `YYYY-MM-DD`).
    pub start_iso: Option<String>,
    /// Optional ISO-8601 end timestamp.
    pub end_iso: Option<String>,
}

/// Dual-timezone 24h (`HHhMM`) presentation showing both the user's local time and the circuit's local time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DualTimeDisplay {
    /// Session start formatted in the client's local timezone (e.g., `"29/01/2027 01h00"`).
    pub client_time: String,
    /// Client UTC offset label (e.g., `"UTC+1"`, `"UTC-5"`, `"UTC+5:30"`).
    pub client_utc_offset: String,
    /// Session start formatted in the circuit's local timezone (e.g., `"29/01/2027 08h00"`).
    pub track_time: String,
    /// Compact circuit clock for banner display (`"08h00"` when on the same calendar date as client,
    /// or full date + clock when crossing midnight).
    pub track_clock_short: String,
    /// Circuit UTC offset label (e.g., `"UTC+8"`, `"UTC+7"`).
    pub track_utc_offset: String,
    /// `true` when the client and circuit share the exact same UTC offset (no duplicate display needed).
    pub same_offset: bool,
}

impl DualTimeDisplay {
    /// Formats a compact single-line string for banners (`"29/01/2027 01h00 • 08h00 circuit"`),
    /// omitting the track time when client and circuit share the same UTC offset.
    pub fn compact_banner(&self, track_suffix: &str) -> String {
        if self.same_offset {
            self.client_time.clone()
        } else {
            format!(
                "{} • {} {track_suffix}",
                self.client_time, self.track_clock_short
            )
        }
    }
}

/// Parses an ISO-8601 timestamp with explicit numeric offset (both RFC 3339 `+07:00`/`Z`
/// and Pulselive Broadcast `+0700` without a colon) preserving its original [`FixedOffset`].
pub fn parse_iso_fixed_offset(raw: &str) -> Option<DateTime<FixedOffset>> {
    let trimmed = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt);
    }
    if let Ok(dt) = DateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S%z") {
        return Some(dt);
    }
    DateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S%.f%z").ok()
}

/// Formats an ISO-8601 timestamp with offset into [`DualTimeDisplay`] (client local time + circuit local time)
/// using 24h `HHhMM` format and automatic `/YYYY` whenever the year differs from `now`.
pub fn format_dual_time_at(raw_iso: &str, now: DateTime<Utc>) -> Option<DualTimeDisplay> {
    let track_dt = parse_iso_fixed_offset(raw_iso)?;
    let client_dt = track_dt.with_timezone(&Local);
    let ref_year = now.with_timezone(&Local).year();

    let client_offset_secs = client_dt.offset().local_minus_utc();
    let track_offset_secs = track_dt.offset().local_minus_utc();

    let client_time = format_date_time_24h(client_dt.date_naive(), client_dt.time(), ref_year);
    let track_time = format_date_time_24h(track_dt.date_naive(), track_dt.time(), ref_year);
    let track_clock_short = if track_dt.date_naive() == client_dt.date_naive() {
        track_dt.format("%Hh%M").to_string()
    } else {
        track_time.clone()
    };

    Some(DualTimeDisplay {
        client_time,
        client_utc_offset: format_utc_offset(client_offset_secs),
        track_time,
        track_clock_short,
        track_utc_offset: format_utc_offset(track_offset_secs),
        same_offset: client_offset_secs == track_offset_secs,
    })
}

fn format_date_time_24h(date: NaiveDate, time: NaiveTime, reference_year: i32) -> String {
    if date.year() == reference_year {
        format!("{} {}", date.format("%d/%m"), time.format("%Hh%M"))
    } else {
        format!("{} {}", date.format("%d/%m/%Y"), time.format("%Hh%M"))
    }
}

fn format_utc_offset(offset_secs: i32) -> String {
    let sign = if offset_secs < 0 { '-' } else { '+' };
    let abs_secs = offset_secs.unsigned_abs();
    let hours = abs_secs / 3_600;
    let mins = (abs_secs % 3_600) / 60;
    if mins == 0 {
        format!("UTC{sign}{hours}")
    } else {
        format!("UTC{sign}{hours}:{mins:02}")
    }
}

impl UpcomingSchedule {
    /// Parses `start_iso` into a UTC [`DateTime`] (handling RFC 3339, `+HHMM`, or date-only `YYYY-MM-DD`).
    pub fn start_utc(&self) -> Option<DateTime<Utc>> {
        parse_iso_to_utc(self.start_iso.as_deref()?)
    }

    /// Parses `end_iso` into a UTC [`DateTime`].
    pub fn end_utc(&self) -> Option<DateTime<Utc>> {
        parse_iso_to_utc(self.end_iso.as_deref()?)
    }

    /// Returns seconds remaining until `start_utc`, or `None` if already started or unparseable.
    pub fn seconds_until_start(&self, now: DateTime<Utc>) -> Option<u64> {
        let start = self.start_utc()?;
        let diff = start.signed_duration_since(now).num_seconds();
        u64::try_from(diff).ok()
    }

    /// Returns `true` when `now` falls inside the active live polling window:
    /// `[start - 2 minutes, end + 15 minutes]` (or `start + 90 minutes` when `end` is absent).
    pub fn is_in_live_window(&self, now: DateTime<Utc>) -> bool {
        let Some(start) = self.start_utc() else {
            return false;
        };
        let window_start = start - chrono::Duration::minutes(2);
        let window_end = self.end_utc().map_or_else(
            || start + chrono::Duration::minutes(90),
            |end| end + chrono::Duration::minutes(15),
        );
        now >= window_start && now <= window_end
    }

    /// Returns both client local time and circuit local time for `start_iso` when an offset timestamp is available.
    pub fn dual_start_time_at(&self, now: DateTime<Utc>) -> Option<DualTimeDisplay> {
        format_dual_time_at(self.start_iso.as_deref()?, now)
    }

    /// Formats `start_iso` in the user's local timezone using unambiguous 24h `HHhMM` format,
    /// automatically appending `/YYYY` whenever the year differs from the current local year
    /// (e.g., `"29/01/2027 01h00"` in 2026, or `"15/03 14h00"` within the same year).
    pub fn formatted_local_start(&self) -> Option<String> {
        self.formatted_local_start_at(Utc::now())
    }

    /// Deterministic variant of [`Self::formatted_local_start`] evaluated relative to `now`.
    pub fn formatted_local_start_at(&self, now: DateTime<Utc>) -> Option<String> {
        let raw = self.start_iso.as_deref()?.trim();
        let current_year = now.with_timezone(&Local).year();
        if let Some(dt) = parse_iso_fixed_offset(raw) {
            let local = dt.with_timezone(&Local);
            return Some(format_date_time_24h(
                local.date_naive(),
                local.time(),
                current_year,
            ));
        }
        if let Ok(date) = NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
            let fmt = if date.year() == current_year {
                "%d/%m"
            } else {
                "%d/%m/%Y"
            };
            return Some(date.format(fmt).to_string());
        }
        Some(raw.to_owned())
    }

    /// Formats the exact local timestamp when smart auto-refresh wakes up (`start - 2 minutes`)
    /// in unambiguous 24h `HHhMM` format, appending `/YYYY` when the year differs from today
    /// (e.g. `"29/01/2027 00h58"`).
    pub fn formatted_local_resume_time(&self) -> Option<String> {
        self.formatted_local_resume_time_at(Utc::now())
    }

    /// Deterministic variant of [`Self::formatted_local_resume_time`] evaluated relative to `now`.
    pub fn formatted_local_resume_time_at(&self, now: DateTime<Utc>) -> Option<String> {
        let raw = self.start_iso.as_deref()?.trim();
        let dt = parse_iso_fixed_offset(raw)?;
        let resume = dt.with_timezone(&Local) - chrono::Duration::minutes(2);
        let current_year = now.with_timezone(&Local).year();
        Some(format_date_time_24h(
            resume.date_naive(),
            resume.time(),
            current_year,
        ))
    }
}

fn parse_iso_to_utc(raw: &str) -> Option<DateTime<Utc>> {
    let trimmed = raw.trim();
    if let Some(dt) = parse_iso_fixed_offset(trimmed) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        let naive = date.and_hms_opt(0, 0, 0)?;
        return Some(Utc.from_utc_datetime(&naive));
    }
    None
}

/// Formats a countdown in seconds into localized `months / days / hours / minutes / seconds`,
/// automatically omitting leading zero units (e.g. omits months when `0`, omits days when `0`).
pub fn format_countdown(total_secs: u64, locale: Locale) -> String {
    const SECS_PER_MIN: u64 = 60;
    const SECS_PER_HOUR: u64 = 3_600;
    const SECS_PER_DAY: u64 = 86_400;
    const SECS_PER_MONTH: u64 = 30 * SECS_PER_DAY;

    let months = total_secs / SECS_PER_MONTH;
    let rem = total_secs % SECS_PER_MONTH;
    let days = rem / SECS_PER_DAY;
    let rem = rem % SECS_PER_DAY;
    let hours = rem / SECS_PER_HOUR;
    let rem = rem % SECS_PER_HOUR;
    let mins = rem / SECS_PER_MIN;
    let secs = rem % SECS_PER_MIN;

    let (mo_lbl, d_lbl) = match locale {
        Locale::En => ("mo", "d"),
        Locale::Fr => ("mois", "j"),
    };

    let mut parts = Vec::with_capacity(5);
    if months > 0 {
        parts.push(format!("{months}{mo_lbl}"));
    }
    if months > 0 || days > 0 {
        parts.push(format!("{days}{d_lbl}"));
    }
    if months > 0 || days > 0 || hours > 0 {
        parts.push(format!("{hours:02}h"));
    }
    if months > 0 || days > 0 || hours > 0 || mins > 0 {
        parts.push(format!("{mins:02}m"));
    }
    parts.push(format!("{secs:02}s"));
    parts.join(" ")
}

/// Normalized operational state of a live timing session for visual emphasis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LiveSessionState {
    /// Session is actively running (`is_live == true`).
    Live,
    /// Session halted under a Red Flag (`status_code == "R"` / `"RED"`).
    RedFlag,
    /// Session temporarily interrupted (`status_code == "I"` / `"INTERRUPTED"`).
    Interrupted,
    /// Session start delayed (`status_code == "D"` / `"DELAYED"`).
    Delayed,
    /// Session has ended (`status_code == "F"` or `!is_live`).
    Finished,
}

/// Live timing snapshot domain model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveTimingSnapshot {
    /// Category name (e.g., `"MotoGP"`).
    pub category: String,
    /// Event title (e.g., `"VALENCIA TEST"`).
    pub event_name: String,
    /// Short three-letter event code (e.g., `"THA"`, `"VC1"`) for reliable cross-linking.
    #[serde(default)]
    pub event_short_name: Option<String>,
    /// Championship season year of the live event when provided by the Timing Gateway.
    #[serde(default)]
    pub season_year: Option<SeasonYear>,
    /// Circuit display name.
    pub circuit_name: String,
    /// Session shortname (e.g., `"FP2"`, `"SQ"`, `"RAC"`).
    pub session_shortname: String,
    /// Full session display name (e.g., `"Session 2"`, `"Race"`).
    #[serde(default)]
    pub session_name: Option<String>,
    /// Open normalized session kind.
    pub session_kind: SessionKind,
    /// Whether the session is currently live.
    pub is_live: bool,
    /// Raw session status code (`"S"`, `"F"`, `"R"`, etc.).
    pub status_code: Option<String>,
    /// Formatted date/time header from Timing Gateway.
    pub date_formatted: Option<String>,
    /// Scheduled race distance in laps (`Some(n)` for GP/Sprint races, `None` for timed sessions).
    #[serde(default)]
    pub total_laps: Option<u32>,
    /// Remaining clock or laps string.
    pub remaining: Option<String>,
    /// Country ISO code (from embedded event circuit).
    pub country_iso: Option<String>,
    /// Unicode flag emoji for the host circuit.
    pub flag_emoji: Option<String>,
    /// Official circuit layout image URL when present.
    pub circuit_asset_url: Option<String>,
    /// Official circuit technical specifications when enriched from Broadcast API.
    #[serde(default)]
    pub circuit_specs: Option<CircuitSpecs>,
    /// Structured track weather enriched best-effort from Results API sessions when published.
    pub weather: Option<TrackWeather>,
    /// Currently active scheduled track session whose live wake-up window `[start - 2m, end + 15m]`
    /// includes `now`, decoupled from [`Self::next_up`] so delayed starts never fall back to standby at `T+0:01`.
    #[serde(default)]
    pub active_schedule_slot: Option<UpcomingSchedule>,
    /// Next scheduled track session (all categories) or next upcoming event with countdown timestamp.
    pub next_up: Option<UpcomingSchedule>,
    /// Ordered rider rows.
    pub riders: Vec<LiveRiderRow>,
}

impl LiveTimingSnapshot {
    /// Classifies the current session state from `status_code` and `is_live`.
    pub fn session_state(&self) -> LiveSessionState {
        if let Some(code) = self.status_code.as_deref().map(str::trim) {
            let upper = code.to_ascii_uppercase();
            match upper.as_str() {
                "R" | "RED" | "RED_FLAG" | "REDFLAG" => return LiveSessionState::RedFlag,
                "I" | "INT" | "INTERRUPTED" => return LiveSessionState::Interrupted,
                "D" | "DEL" | "DELAYED" => return LiveSessionState::Delayed,
                _ => {}
            }
        }
        if self.is_live {
            LiveSessionState::Live
        } else {
            LiveSessionState::Finished
        }
    }

    /// Returns `true` when this snapshot corresponds to the exact scheduled track session `slot`
    /// (matching event shortname when both are present, category, and session short label).
    #[must_use]
    pub fn matches_schedule_slot(&self, slot: &UpcomingSchedule) -> bool {
        let Some(slot_session) = slot.session_label.as_deref() else {
            return false;
        };
        if normalize_alnum_lower(&self.session_shortname) != normalize_alnum_lower(slot_session) {
            return false;
        }
        if let Some(slot_cat) = slot.category_name.as_deref()
            && normalize_alnum_lower(&self.category) != normalize_alnum_lower(slot_cat)
        {
            return false;
        }
        if let (Some(snap_ev), Some(slot_ev)) = (
            self.event_short_name.as_deref(),
            slot.event_short_name.as_deref(),
        ) && normalize_alnum_lower(snap_ev) != normalize_alnum_lower(slot_ev)
        {
            return false;
        }
        true
    }

    /// Returns `true` when at least one rider has recorded a completed lap or non-zero lap time,
    /// distinguishing a truly finished session from a pre-populated empty grid before lights out
    /// (where Pulselive emits `"lap_time": "0.000"` and `"num_lap": 0`).
    #[must_use]
    pub fn has_recorded_lap_activity(&self) -> bool {
        self.riders.iter().any(|r| {
            r.laps.is_some_and(|l| l > 0)
                || r.best_lap
                    .as_deref()
                    .is_some_and(|t| t.trim().chars().any(|c| matches!(c, '1'..='9')))
        })
    }

    /// Determines whether live polling should stay active at UTC timestamp `now`:
    /// - Always `true` during `Live`, `RedFlag`, `Interrupted`, or `Delayed` sessions.
    /// - During `Finished`, stays `true` while an active scheduled window `[start - 2m, end + 15m]`
    ///   is open UNLESS the snapshot already confirms that exact scheduled slot as `Finished`
    ///   (either past scheduled `end`, or past `start` with recorded lap activity).
    #[must_use]
    pub fn should_poll_live_at(&self, now: DateTime<Utc>) -> bool {
        if self.session_state() != LiveSessionState::Finished {
            return true;
        }
        let Some(slot) = self.active_schedule_slot.as_ref().or(self.next_up.as_ref()) else {
            return false;
        };
        if !slot.is_in_live_window(now) {
            return false;
        }
        if self.matches_schedule_slot(slot) {
            let past_end = slot.end_utc().is_some_and(|end| now >= end);
            let past_start_with_laps = slot.start_utc().is_some_and(|start| now > start)
                && self.has_recorded_lap_activity();
            if past_end || past_start_with_laps {
                return false;
            }
        }
        true
    }
}

fn normalize_alnum_lower(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
