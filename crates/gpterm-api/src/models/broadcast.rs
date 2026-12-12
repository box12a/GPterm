//! Defensive DTOs for the MotoGP Pulselive Broadcast API (`/events`, `/riders`, `/teams`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::models::common::{
    CountryDto, MeasurementUnitsDto, MediaAssetDto, deserialize_map_or_empty_seq,
    deserialize_null_default, deserialize_opt_f64_from_any, deserialize_opt_positive_u32,
    deserialize_opt_string_from_any, deserialize_opt_u16_lossy, deserialize_opt_u32_lossy,
};
use crate::models::results::SeasonDto;
use crate::types::{CategoryUuid, CircuitUuid, ConstructorUuid, EventUuid, RiderUuid, TeamUuid};

/// Category entry returned inside Broadcast events and schedules.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BroadcastCategoryDto {
    /// Broadcast API category UUID.
    pub id: Option<CategoryUuid>,
    /// Short acronym (e.g., `"MGP"`, `"MT2"`, `"MT3"`).
    pub acronym: Option<String>,
    /// Category name (e.g., `"MotoGP"`, `"Moto2"`, `"Moto3"`).
    pub name: Option<String>,
    /// Whether the category is active.
    pub active: Option<bool>,
    /// Shared numeric timing/legacy ID (`3` = MotoGP, `2` = Moto2, `1` = Moto3).
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub timing_id: Option<u32>,
    /// Shared numeric legacy ID (used on rider/team career steps; Pulselive emits `-1` for `500cc`).
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub legacy_id: Option<u32>,
    /// Display priority order.
    pub priority: Option<u32>,
}

/// Per-category race distance and lap count metadata embedded in a Broadcast event.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventCategoryMetaDto {
    /// Broadcast category UUID.
    pub category_id: Option<CategoryUuid>,
    /// Shared numeric category timing ID (`3` = MotoGP).
    pub category_timing_id: Option<u32>,
    /// Race lap count.
    pub num_laps: Option<u32>,
    /// Sprint lap count (MotoGP).
    pub sprint_num_laps: Option<u32>,
    /// Red-flag lap threshold for full points.
    pub red_flag: Option<u32>,
    /// Sprint red-flag lap threshold.
    pub sprint_red_flag: Option<u32>,
    /// Total race distance in multiple units.
    pub distance: Option<MeasurementUnitsDto>,
}

/// Track configuration embedded in a Broadcast circuit.
///
/// **Pulselive quirk**: The upstream JSON uses the misspelled key `"lenght"` / `"lenght_units"`.
/// We accept both `"lenght"` and `"length"` via `#[serde(alias = ...)]`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CircuitTrackDto {
    /// Track layout UUID.
    pub id: Option<String>,
    /// Track length string in meters (upstream key: `"lenght"`).
    #[serde(
        rename = "lenght",
        alias = "length",
        deserialize_with = "deserialize_opt_string_from_any"
    )]
    pub length: Option<String>,
    /// Track length in multiple units (upstream key: `"lenght_units"`).
    #[serde(rename = "lenght_units", alias = "length_units")]
    pub length_units: Option<MeasurementUnitsDto>,
    /// Track width string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub width: Option<String>,
    /// Track width in multiple units.
    pub width_units: Option<MeasurementUnitsDto>,
    /// Longest straight string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub longest_straight: Option<String>,
    /// Longest straight in multiple units.
    pub longest_straight_units: Option<MeasurementUnitsDto>,
    /// Left corner count.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub left_corners: Option<String>,
    /// Right corner count.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub right_corners: Option<String>,
    /// Whether this track layout is currently active.
    pub is_active: Option<bool>,
    /// Visual assets for the track layout keyed by variant (`"info"` SVG, `"simple"` PNG, etc.).
    #[serde(deserialize_with = "deserialize_map_or_empty_seq")]
    pub assets: BTreeMap<String, Option<MediaAssetDto>>,
}

/// Detailed circuit metadata returned by `GET /events` and `GET /events/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BroadcastCircuitDto {
    /// Broadcast circuit UUID.
    pub id: Option<CircuitUuid>,
    /// Official circuit name.
    pub name: Option<String>,
    /// Two-letter ISO country code.
    pub iso_code: Option<String>,
    /// Country name.
    pub country: Option<String>,
    /// Region/province code.
    pub region: Option<String>,
    /// City name.
    pub city: Option<String>,
    /// Geographic latitude as string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub lat: Option<String>,
    /// Geographic longitude as string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub lng: Option<String>,
    /// Construction year.
    pub constructed: Option<u16>,
    /// Circuit designer name.
    pub designer: Option<String>,
    /// Last modification year.
    pub modified: Option<u16>,
    /// Numeric timing ID.
    pub timing_id: Option<u32>,
    /// Track configurations for this circuit.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub tracks: Vec<CircuitTrackDto>,
}

/// Individual broadcast/track session slot in an event's weekend schedule.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventBroadcastSlotDto {
    /// Broadcast slot UUID.
    pub id: Option<String>,
    /// Short session code (e.g., `"FP1"`, `"PR"`, `"Q1"`, `"Q2"`, `"SPR"`, `"RAC"`, `"SHOW"`).
    pub shortname: Option<String>,
    /// Human-readable slot name (e.g., `"Free Practice Nr. 1"`, `"Group Photo"`).
    pub name: Option<String>,
    /// ISO-8601 start timestamp with local track offset.
    pub date_start: Option<String>,
    /// ISO-8601 end timestamp with local track offset.
    pub date_end: Option<String>,
    /// Slot type (e.g., `"SPORT"`, `"MEDIA"`).
    #[serde(rename = "type")]
    pub slot_type: Option<String>,
    /// Slot kind (e.g., `"RACE"`, `"PRACTICE"`, `"QUALIFYING"`, `"PRESS"`).
    pub kind: Option<String>,
    /// Slot status (e.g., `"FINISHED"`, `"LIVE"`, `"NOT-STARTED"`).
    pub status: Option<String>,
    /// Scheduled lap count when applicable.
    pub num_laps: Option<u32>,
    /// Whether live timing is available for this slot.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub has_timing: bool,
    /// Whether this slot is currently live.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub is_live: bool,
    /// Whether live timing is currently streaming.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub is_live_timing: bool,
    /// Zero-based Grand Prix weekend day index (`0` = Thursday, `1` = Friday, `2` = Saturday, `3` = Sunday).
    pub gp_day: Option<u8>,
    /// Associated category.
    pub category: Option<BroadcastCategoryDto>,
}

/// Day option in an event's schedule.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleDayOptionDto {
    /// Unix timestamp for the day.
    pub date: Option<i64>,
    /// Day name (e.g., `"Friday"`, `"Saturday"`, `"Sunday"`).
    pub name: Option<String>,
    /// Day of month (`1..=31`).
    pub day: Option<u8>,
    /// Month name (e.g., `"March"`).
    pub month: Option<String>,
    /// Grand Prix day index.
    pub gp_day: Option<u8>,
}

/// Weekend schedule wrapper embedded in a Broadcast event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventScheduleDto {
    /// Ordered list of weekend days.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub options: Vec<ScheduleDayOptionDto>,
    /// Currently selected day index.
    pub selected_day: Option<u8>,
}

/// Broadcast-enriched event returned by `GET /events?seasonYear=...` and `GET /events/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BroadcastEventDto {
    /// Broadcast event UUID (matches `toad_api_uuid` in Results API).
    pub id: Option<EventUuid>,
    /// Event display name.
    pub name: Option<String>,
    /// Short three-letter code (e.g., `"THA"`, `"VAL"`).
    pub shortname: Option<String>,
    /// Additional location label.
    pub additional_name: Option<String>,
    /// Host country ISO code string (e.g., `"TH"`, `"ES"`).
    pub country: Option<String>,
    /// ISO-8601 start timestamp.
    pub date_start: Option<String>,
    /// ISO-8601 end timestamp.
    pub date_end: Option<String>,
    /// Event kind (`"GP"`, `"TEST"`, etc.).
    pub kind: Option<String>,
    /// Event status (`"FINISHED"`, `"NOT-STARTED"`, `"LIVE"`).
    pub status: Option<String>,
    /// IANA-like timezone string.
    pub time_zone: Option<String>,
    /// Official hashtag.
    pub hashtag: Option<String>,
    /// Season metadata object.
    pub season: Option<SeasonDto>,
    /// Round/sequence index.
    pub sequence: Option<u32>,
    /// Detailed circuit and track metadata.
    pub circuit: Option<BroadcastCircuitDto>,
    /// Official visual assets (`FLAG`, `BACKGROUND`, `TOP`, etc.).
    #[serde(deserialize_with = "deserialize_null_default")]
    pub assets: Vec<MediaAssetDto>,
    /// Categories participating in this event.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub categories: Vec<BroadcastCategoryDto>,
    /// Per-category lap count & distance metadata.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub event_categories: Vec<EventCategoryMetaDto>,
    /// Full weekend broadcast & track session schedule.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub broadcasts: Vec<EventBroadcastSlotDto>,
    /// Weekend day tabs.
    pub schedule: Option<EventScheduleDto>,
}

/// Constructor summary returned by Broadcast `/riders` and `/teams`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BroadcastConstructorDto {
    /// Broadcast constructor UUID.
    pub id: Option<ConstructorUuid>,
    /// Constructor name (e.g., `"Ducati"`, `"Yamaha"`, `"Aprilia"`).
    pub name: Option<String>,
    /// Legacy numeric ID.
    pub legacy_id: Option<u32>,
}

/// Team profile with official MotoGP hex colors and visual assets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BroadcastTeamSummaryDto {
    /// Broadcast team UUID.
    pub id: Option<TeamUuid>,
    /// Official team name.
    pub name: Option<String>,
    /// Legacy numeric team ID.
    pub legacy_id: Option<u32>,
    /// Team tier/type (e.g., `"Official"`, `"Independent"`).
    #[serde(rename = "type")]
    pub team_type: Option<String>,
    /// Official primary hex color (e.g., `"#ad0000"`, `"#9baee4"`).
    pub color: Option<String>,
    /// Official foreground text hex color (e.g., `"#ffffff"`, `"#383838"`).
    pub text_color: Option<String>,
    /// Optional team banner background URL.
    pub background_picture: Option<String>,
    /// Optional team main picture URL.
    pub picture: Option<String>,
    /// Team's motorcycle constructor.
    pub constructor: Option<BroadcastConstructorDto>,
    /// Team's championship category.
    pub category: Option<BroadcastCategoryDto>,
}

/// Pair of main/secondary picture URLs in a rider's career step.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PicturePairDto {
    /// Primary image URL.
    pub main: Option<String>,
    /// Secondary image URL.
    pub secondary: Option<String>,
}

/// Official rider visual assets (portraits, bike, helmet, racing number).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RiderPicturesDto {
    /// Profile cutout/headshot images.
    pub profile: Option<PicturePairDto>,
    /// Motorcycle images.
    pub bike: Option<PicturePairDto>,
    /// Helmet images.
    pub helmet: Option<PicturePairDto>,
    /// Official stylized number graphic URL.
    pub number: Option<String>,
    /// Portrait photo URL.
    pub portrait: Option<String>,
}

/// Single season entry in a rider's career (including team colors and photos).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CareerStepDto {
    /// Career step UUID.
    pub id: Option<String>,
    /// Championship season year.
    pub season: Option<u16>,
    /// Racing number for that season.
    pub number: Option<u32>,
    /// Sponsored team name.
    pub sponsored_team: Option<String>,
    /// Detailed team summary with official hex colors.
    pub team: Option<BroadcastTeamSummaryDto>,
    /// Championship category for that season.
    pub category: Option<BroadcastCategoryDto>,
    /// Short rider-number code (e.g., `"MM93"`, `"SG03"`).
    pub short_nickname: Option<String>,
    /// Whether this is the rider's active career step.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub current: bool,
    /// Whether the rider is currently listed on the starting grid.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub in_grid: bool,
    /// Official rider visual assets for this season.
    pub pictures: Option<RiderPicturesDto>,
}

/// Rider profile returned by `GET /riders?seasonYear=...` and `GET /riders/{id}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BroadcastRiderDto {
    /// Broadcast rider UUID (matches `riders_api_uuid` in Results API).
    pub id: Option<RiderUuid>,
    /// Given name.
    pub name: Option<String>,
    /// Family name.
    pub surname: Option<String>,
    /// Optional nickname.
    pub nickname: Option<String>,
    /// Legacy numeric rider ID.
    pub legacy_id: Option<u64>,
    /// Nationality and official SVG flag URL.
    pub country: Option<CountryDto>,
    /// Birth date (`YYYY-MM-DD`).
    pub birth_date: Option<String>,
    /// Birth city.
    pub birth_city: Option<String>,
    /// Birth country.
    pub birth_country: Option<String>,
    /// Current age in years.
    pub years_old: Option<u8>,
    /// Debut season year.
    pub start_year: Option<u16>,
    /// Retirement year if retired.
    pub retired_year: Option<u16>,
    /// Whether the rider is retired.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub retired: bool,
    /// Whether the rider is a MotoGP Legend (present on rider detail endpoint).
    pub legend: Option<bool>,
    /// Active career step (team colors, number, photos).
    pub current_career_step: Option<CareerStepDto>,
    /// Full season-by-season career history (present on `GET /riders/{id}`).
    #[serde(deserialize_with = "deserialize_null_default")]
    pub career: Vec<CareerStepDto>,
}

/// Team roster returned by `GET /teams?categoryUuid=...&seasonYear=...`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BroadcastTeamDto {
    /// Broadcast team UUID.
    pub id: Option<TeamUuid>,
    /// Official team name.
    pub name: Option<String>,
    /// Legacy numeric team ID.
    pub legacy_id: Option<u32>,
    /// Team tier/type (e.g., `"Official"`, `"Independent"`).
    #[serde(rename = "type")]
    pub team_type: Option<String>,
    /// Official primary hex color (e.g., `"#5f259f"`, `"#ad0000"`).
    pub color: Option<String>,
    /// Official foreground text hex color (e.g., `"#ffffff"`).
    pub text_color: Option<String>,
    /// Optional team banner background URL.
    pub background_picture: Option<String>,
    /// Optional team main picture URL.
    pub picture: Option<String>,
    /// Team's motorcycle constructor.
    pub constructor: Option<BroadcastConstructorDto>,
    /// Team's championship category.
    pub category: Option<BroadcastCategoryDto>,
    /// Riders belonging to this team.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub riders: Vec<BroadcastRiderDto>,
    /// Social media profile links keyed by platform name.
    #[serde(deserialize_with = "deserialize_map_or_empty_seq")]
    pub social_media: BTreeMap<String, Option<String>>,
}

/// Season-by-season career championship statistics entry returned by
/// `GET /riders/{legacyId}/statistics`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RiderSeasonStatDto {
    /// Championship season year (emitted by Pulselive as a string like `"2026"`).
    #[serde(deserialize_with = "deserialize_opt_u16_lossy")]
    pub season: Option<u16>,
    /// Championship category name (e.g., `"MotoGP™"`, `"Moto2™"`, `"Moto3™"`).
    pub category: Option<String>,
    /// Rider full name.
    pub rider: Option<String>,
    /// Constructor name for that season (e.g., `"Ducati"`, `"Kalex"`, `"CFMOTO"`).
    pub constructor: Option<String>,
    /// Number of Grand Prix race starts in that season.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub starts: u32,
    /// Race victories (`1st` place finishes).
    #[serde(deserialize_with = "deserialize_null_default")]
    pub first_position: u32,
    /// Second-place finishes.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub second_position: u32,
    /// Third-place finishes.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub third_position: u32,
    /// Total Grand Prix podiums.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub podiums: u32,
    /// Pole positions.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub poles: u32,
    /// Total championship points (may be fractional, e.g., `154.5`).
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub points: Option<f64>,
    /// Final championship position (`None` when Pulselive emits `0` for unranked/non-starter).
    #[serde(deserialize_with = "deserialize_opt_positive_u32")]
    pub position: Option<u32>,
}
