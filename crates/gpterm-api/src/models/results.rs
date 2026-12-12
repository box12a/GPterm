//! Defensive DTOs for the MotoGP Pulselive Results API (`/results/...`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::models::common::{
    CountryDto, DocumentFileDto, deserialize_map_or_empty_seq, deserialize_null_default,
    deserialize_opt_f64_from_any, deserialize_opt_positive_u32, deserialize_opt_string_from_any,
    deserialize_opt_u32_lossy,
};
use crate::types::{
    CategoryUuid, CircuitUuid, ConstructorUuid, EventUuid, RiderUuid, SeasonUuid, SeasonYear,
    SessionKind, SessionUuid, TeamUuid,
};

/// Season summary returned by `GET /results/seasons`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonDto {
    /// Season UUID used across Results API queries.
    pub id: SeasonUuid,
    /// Optional season display name (frequently `null`).
    #[serde(default)]
    pub name: Option<String>,
    /// Calendar year (e.g., `2025`, `2027`).
    pub year: SeasonYear,
    /// Whether MotoGP currently marks this season as the active/current season.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub current: bool,
    /// Optional active flag returned on nested season objects.
    #[serde(default)]
    pub active: Option<bool>,
}

/// Championship category returned by `GET /results/categories?seasonUuid=...`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultsCategoryDto {
    /// Results API category UUID (distinct from Broadcast API category UUIDs; link via `legacy_id`).
    pub id: CategoryUuid,
    /// Official category display name (e.g., `"MotoGP™"`, `"Moto2™"`, `"Moto3™"`, `"MotoE™"`).
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    /// Shared numeric legacy identifier (e.g., `3` for MotoGP, `2` for Moto2, `1` for Moto3).
    #[serde(default, deserialize_with = "deserialize_opt_u32_lossy")]
    pub legacy_id: Option<u32>,
}

/// Circuit summary embedded in Results API events.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResultsCircuitDto {
    /// Circuit UUID.
    pub id: Option<CircuitUuid>,
    /// Official circuit name.
    pub name: Option<String>,
    /// Legacy numeric circuit identifier.
    pub legacy_id: Option<u32>,
    /// City/locality name (e.g., `"Buriram"`).
    pub place: Option<String>,
    /// Three-letter nation code (e.g., `"THA"`).
    pub nation: Option<String>,
}

/// Legacy category-to-event identifier mapping embedded in Results events.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventLegacyIdDto {
    /// Numeric category legacy ID (`3` = MotoGP).
    #[serde(rename = "categoryId")]
    pub category_id: Option<u32>,
    /// Numeric event legacy ID.
    #[serde(rename = "eventId")]
    pub event_id: Option<u32>,
}

/// Event (Grand Prix or official test) returned by `GET /results/events?seasonUuid=...`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultsEventDto {
    /// Results API event UUID.
    pub id: EventUuid,
    /// Official event name (e.g., `"GRAND PRIX OF THAILAND"`).
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub name: String,
    /// Title-sponsored event name (e.g., `"PT Grand Prix of Thailand"`).
    #[serde(default)]
    pub sponsored_name: Option<String>,
    /// Short display/location name (e.g., `"THAILAND"`).
    #[serde(default)]
    pub additional_name: Option<String>,
    /// Three-letter event short code (e.g., `"THA"`, `"VAL"`, `"VC1"`).
    #[serde(default)]
    pub short_name: Option<String>,
    /// Whether this event is an official test rather than a championship Grand Prix.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub test: bool,
    /// Event status (e.g., `"FINISHED"`, `"NOT-STARTED"`, `"LIVE"`).
    #[serde(default)]
    pub status: Option<String>,
    /// Start date (`YYYY-MM-DD`).
    #[serde(default)]
    pub date_start: Option<String>,
    /// End date (`YYYY-MM-DD`).
    #[serde(default)]
    pub date_end: Option<String>,
    /// Cross-reference UUID for the Broadcast API (`GET /events/{toad_api_uuid}`).
    #[serde(default)]
    pub toad_api_uuid: Option<EventUuid>,
    /// Host country metadata.
    #[serde(default)]
    pub country: Option<CountryDto>,
    /// Circuit metadata.
    #[serde(default)]
    pub circuit: Option<ResultsCircuitDto>,
    /// Official event-level PDF reports keyed by report name.
    #[serde(default, deserialize_with = "deserialize_map_or_empty_seq")]
    pub event_files: BTreeMap<String, DocumentFileDto>,
    /// Legacy numeric IDs per category.
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub legacy_id: Vec<EventLegacyIdDto>,
}

/// Weather and track surface snapshot attached to a session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionConditionDto {
    /// Track surface state (e.g., `"Dry"`, `"Wet"`).
    pub track: Option<String>,
    /// Ambient air temperature string (e.g., `"33º"`).
    pub air: Option<String>,
    /// Relative humidity string (e.g., `"39%"`).
    pub humidity: Option<String>,
    /// Asphalt temperature string (e.g., `"47º"`).
    pub ground: Option<String>,
    /// Weather description (e.g., `"Clear"`, `"Partly-Cloudy"`).
    pub weather: Option<String>,
}

/// Track session returned by `GET /results/sessions?eventUuid=...&categoryUuid=...`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultsSessionDto {
    /// Results API session UUID.
    pub id: SessionUuid,
    /// Raw API session type code (e.g., `"FP"`, `"PR"`, `"Q"`, `"SQ"`, `"SPR"`, `"WUP"`, `"RAC"`).
    #[serde(
        rename = "type",
        default,
        deserialize_with = "deserialize_null_default"
    )]
    pub session_type: String,
    /// Optional session sequence number (e.g., `Some(1)` for `FP1` / `Q1`).
    #[serde(default)]
    pub number: Option<u32>,
    /// Session status (e.g., `"FINISHED"`, `"NOT-STARTED"`, `"LIVE"`).
    #[serde(default)]
    pub status: Option<String>,
    /// ISO-8601 session start timestamp.
    #[serde(default)]
    pub date: Option<String>,
    /// Optional weather/track conditions.
    #[serde(default)]
    pub condition: Option<SessionConditionDto>,
    /// Optional circuit summary when embedded.
    #[serde(default)]
    pub circuit: Option<String>,
    /// Optional session-level PDF documents.
    #[serde(default, deserialize_with = "deserialize_map_or_empty_seq")]
    pub session_files: BTreeMap<String, DocumentFileDto>,
}

impl ResultsSessionDto {
    /// Returns the normalized, forward-compatible [`SessionKind`].
    pub fn kind(&self) -> SessionKind {
        SessionKind::from_api_code(&self.session_type)
    }

    /// Returns the formatted short label combining `session_type` and `number` (e.g., `"FP1"`, `"Q2"`, `"SPR"`).
    pub fn short_label(&self) -> String {
        SessionKind::format_short_label(&self.session_type, self.number)
    }
}

/// Rider reference embedded in Results classifications, standings, and grids.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResultsRiderDto {
    /// Results API rider UUID.
    pub id: Option<RiderUuid>,
    /// Rider full display name (e.g., `"Marc Marquez"`).
    pub full_name: Option<String>,
    /// Rider nationality metadata.
    pub country: Option<CountryDto>,
    /// Numeric legacy rider ID.
    pub legacy_id: Option<u64>,
    /// Cross-reference UUID for the Broadcast API (`GET /riders/{riders_api_uuid}`).
    pub riders_api_uuid: Option<RiderUuid>,
    /// Alternate cross-reference UUID field emitted alongside `riders_api_uuid`.
    pub riders_id: Option<RiderUuid>,
    /// Racing number (e.g., `93`).
    pub number: Option<u32>,
}

/// Team reference embedded in Results classifications and standings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResultsTeamDto {
    /// Results API team UUID.
    pub id: Option<TeamUuid>,
    /// Official team name (e.g., `"Ducati Lenovo Team"`).
    pub name: Option<String>,
    /// Legacy numeric team ID.
    pub legacy_id: Option<u32>,
    /// Optional nested season summary.
    pub season: Option<SeasonDto>,
}

/// Constructor reference embedded in Results classifications and standings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResultsConstructorDto {
    /// Constructor UUID.
    pub id: Option<ConstructorUuid>,
    /// Constructor name (e.g., `"Ducati"`, `"Aprilia"`, `"KTM"`).
    pub name: Option<String>,
    /// Legacy numeric constructor ID.
    pub legacy_id: Option<u32>,
}

/// Best lap details in practice/qualifying classifications and circuit records.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BestLapDto {
    /// Lap number on which the best time was achieved.
    pub number: Option<u32>,
    /// Formatted lap time string (e.g., `"01:28.782"`).
    pub time: Option<String>,
}

/// Time gaps attached to a classification row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClassificationGapDto {
    /// Gap to the session leader (e.g., `"0.000"`, `"1.732"`).
    pub first: Option<String>,
    /// Gap to the rider immediately ahead (practice/qualifying).
    pub prev: Option<String>,
    /// Laps down in race classifications (e.g., `"0"`, `"1"`).
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub lap: Option<String>,
}

/// Single row of a session classification (covers both Race/Sprint and Practice/Qualifying formats).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClassificationEntryDto {
    /// Classification row UUID.
    pub id: Option<String>,
    /// Finishing/session position (`None` for unclassified/DNF riders).
    #[serde(deserialize_with = "deserialize_opt_positive_u32")]
    pub position: Option<u32>,
    /// Rider identity and cross-reference IDs.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub rider: ResultsRiderDto,
    /// Rider's team for this session.
    pub team: Option<ResultsTeamDto>,
    /// Motorcycle constructor.
    pub constructor: Option<ResultsConstructorDto>,
    /// Best lap (present in Grand Prix practice, qualifying, and warmup).
    pub best_lap: Option<BestLapDto>,
    /// Fastest lap string (present on official test sessions with `test=true`).
    pub fastest_lap: Option<String>,
    /// Total race/sprint time (present in race/sprint classifications).
    pub time: Option<String>,
    /// Total laps completed.
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub total_laps: Option<u32>,
    /// Average speed in km/h (race/sprint).
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub average_speed: Option<f64>,
    /// Top speed in km/h (practice/qualifying).
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub top_speed: Option<f64>,
    /// Gaps to first/previous/laps.
    pub gap: Option<ClassificationGapDto>,
    /// Championship points awarded (races and sprints).
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub points: Option<f64>,
    /// Official classification status code (e.g., `"INSTND"`, `"OUTSTND"`, `"NOTFINISHFIRST"`, `"NC"`, `"DNF"`, `"DNS"`).
    pub status: Option<String>,
}

impl ClassificationEntryDto {
    /// Returns the primary non-empty lap/race time across Grand Prix practice (`best_lap.time`),
    /// official tests (`fastest_lap`), and races (`time`).
    pub fn primary_time(&self) -> Option<&str> {
        fn non_empty(opt: Option<&str>) -> Option<&str> {
            opt.map(str::trim).filter(|s| !s.is_empty())
        }
        non_empty(self.best_lap.as_ref().and_then(|b| b.time.as_deref()))
            .or_else(|| non_empty(self.fastest_lap.as_deref()))
            .or_else(|| non_empty(self.time.as_deref()))
    }
}

/// Circuit or session lap record attached to a classification response.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionRecordDto {
    /// Record category (e.g., `"poleLap"`, `"recordLap"`, `"bestRaceLap"`).
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Record holder.
    pub rider: Option<ResultsRiderDto>,
    /// Record lap details.
    #[serde(rename = "bestLap")]
    pub best_lap: Option<BestLapDto>,
    /// Average speed in km/h (often emitted as a string by Pulselive).
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub speed: Option<f64>,
    /// Year the record was set.
    pub year: Option<u16>,
    /// Whether this record was broken during the session.
    #[serde(rename = "isNewRecord")]
    pub is_new_record: Option<bool>,
}

/// Full response returned by `GET /results/session/{sessionUuid}/classification`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionClassificationResponseDto {
    /// Ordered classification rows.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub classification: Vec<ClassificationEntryDto>,
    /// Associated track/session records.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub records: Vec<SessionRecordDto>,
    /// Direct URL to the main official Classification PDF.
    pub file: Option<String>,
    /// Map of additional official PDF reports (`analysis`, `lap_chart`, `maximum_speed`, etc.).
    #[serde(deserialize_with = "deserialize_map_or_empty_seq")]
    pub files: BTreeMap<String, DocumentFileDto>,
}

/// Single entry returned by `GET /results/event/{eventUuid}/category/{categoryUuid}/grid`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridPositionDto {
    /// Starting grid position (`1` = pole position).
    pub qualifying_position: Option<u32>,
    /// Qualifying lap time string.
    pub qualifying_time: Option<String>,
    /// Team display name.
    pub team_name: Option<String>,
    /// Rider reference.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub rider: ResultsRiderDto,
    /// Category reference.
    pub category: Option<ResultsCategoryDto>,
}

/// Single rider row returned by `GET /v1/results/standings` or `GET /v2/results/world-standings?type=rider`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RiderStandingEntryDto {
    /// Standing entry UUID.
    pub id: Option<String>,
    /// World championship position.
    pub position: Option<u32>,
    /// Rider details.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub rider: ResultsRiderDto,
    /// Rider's team (nested object in legacy `v1` payloads).
    pub team: Option<ResultsTeamDto>,
    /// Flat team display name (emitted by `v2/results/world-standings`).
    pub team_name: Option<String>,
    /// Rider's constructor.
    pub constructor: Option<ResultsConstructorDto>,
    /// Last contributing session type (e.g., `"RAC"`, `"SPR"`).
    pub session: Option<String>,
    /// Total championship points (may be fractional, e.g., `302.5`).
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub points: Option<f64>,
    /// Points gap behind championship leader (`v2`).
    #[serde(
        rename = "pointsFromFirst",
        deserialize_with = "deserialize_opt_f64_from_any"
    )]
    pub points_from_first: Option<f64>,
    /// Points gap behind next rider ahead (`v2`).
    #[serde(
        rename = "pointsFromPrevious",
        deserialize_with = "deserialize_opt_f64_from_any"
    )]
    pub points_from_previous: Option<f64>,
    /// Grand Prix wins.
    pub race_wins: Option<u32>,
    /// Grand Prix podiums.
    pub podiums: Option<u32>,
    /// Tissot Sprint wins.
    pub sprint_wins: Option<u32>,
    /// Tissot Sprint podiums.
    pub sprint_podiums: Option<u32>,
    /// Recent Grand Prix finishing positions keyed by event shortname.
    #[serde(deserialize_with = "deserialize_map_or_empty_seq")]
    pub last_positions: BTreeMap<String, Option<u32>>,
    /// Recent Sprint finishing positions keyed by event shortname.
    #[serde(deserialize_with = "deserialize_map_or_empty_seq")]
    pub sprint_last_positions: BTreeMap<String, Option<u32>>,
    /// Position delta since the previous round.
    pub position_change: Option<i32>,
}

/// Classification kind queried on `GET /motogp/v2/results/world-standings?type=...`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorldStandingKind {
    /// World Championship Riders Standings (`type=rider`).
    Rider,
    /// Official FIM Constructors Championship Standings (`type=constructor`).
    Constructor,
    /// Official FIM Teams Championship Standings (`type=team`).
    Team,
}

impl WorldStandingKind {
    /// Returns the exact `type` query parameter value expected by Pulselive `v2`.
    #[must_use]
    pub const fn as_query_str(self) -> &'static str {
        match self {
            Self::Rider => "rider",
            Self::Constructor => "constructor",
            Self::Team => "team",
        }
    }
}

/// Official report URLs returned under `files` by `GET /motogp/v2/results/world-standings`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldStandingsFilesDto {
    /// Official World Standings PDF report URL.
    pub pdf: Option<String>,
    /// Official World Standings XML export URL.
    pub xml: Option<String>,
}

/// Official Constructor row returned by `GET /motogp/v2/results/world-standings?type=constructor`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldStandingConstructorEntryDto {
    /// Standing entry UUID.
    pub id: Option<String>,
    /// Official Constructors championship position.
    pub position: Option<u32>,
    /// Explicit tie-break ordering index.
    pub ordering: Option<u32>,
    /// Constructor identity (`id`, `name`, `legacy_id`).
    pub constructor: Option<ResultsConstructorDto>,
    /// Official FIM constructor championship points.
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub points: Option<f64>,
}

/// Official Team row returned by `GET /motogp/v2/results/world-standings?type=team`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldStandingTeamEntryDto {
    /// Standing entry UUID.
    pub id: Option<String>,
    /// Official Teams championship position.
    pub position: Option<u32>,
    /// Explicit tie-break ordering index.
    pub ordering: Option<u32>,
    /// Official team display name.
    pub team: Option<String>,
    /// Official FIM team championship points.
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub points: Option<f64>,
}

/// Polymorphic `classification` wrapper inside `GET /motogp/v2/results/world-standings`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldStandingsClassificationDto {
    /// Populated when `type=rider`.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub rider: Vec<RiderStandingEntryDto>,
    /// Populated when `type=constructor`.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub constructor: Vec<WorldStandingConstructorEntryDto>,
    /// Populated when `type=team`.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub team: Vec<WorldStandingTeamEntryDto>,
}

/// Full response returned by `GET /motogp/v2/results/world-standings`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldStandingsResponseDto {
    /// Classification payload (exactly one of `rider`, `constructor`, or `team` is non-empty).
    #[serde(deserialize_with = "deserialize_null_default")]
    pub classification: WorldStandingsClassificationDto,
    /// Official PDF and XML report URLs.
    pub files: Option<WorldStandingsFilesDto>,
    /// Whether the standings snapshot is marked official by FIM/MotoGP.
    pub official: Option<bool>,
}

/// Response returned by `GET /results/standings?seasonUuid=...&categoryUuid=...`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StandingsResponseDto {
    /// Official World Standings PDF URL.
    pub file: Option<String>,
    /// Official XML standings export URL.
    #[serde(rename = "xmlFile")]
    pub xml_file: Option<String>,
    /// Ordered rider standings entries.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub classification: Vec<RiderStandingEntryDto>,
}

/// Single row returned by `GET /results/standings/bmwaward?seasonUuid=...`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BmwAwardEntryDto {
    /// Entry UUID.
    pub id: Option<String>,
    /// Qualifying championship position.
    pub position: Option<u32>,
    /// Rider details.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub rider: ResultsRiderDto,
    /// Team details.
    pub team: Option<ResultsTeamDto>,
    /// Constructor details.
    pub constructor: Option<ResultsConstructorDto>,
    /// Three-letter rider country short name (e.g., `"SPA"`).
    #[serde(rename = "countryShortName")]
    pub country_short_name: Option<String>,
    /// Accumulated BMW M Award points.
    #[serde(deserialize_with = "deserialize_opt_f64_from_any")]
    pub points: Option<f64>,
}

/// Response returned by `GET /results/standings/bmwaward?seasonUuid=...`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BmwAwardResponseDto {
    /// Official BMW M Award PDF URL.
    pub file: Option<String>,
    /// Ordered BMW M Award qualifying standings entries.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub classification: Vec<BmwAwardEntryDto>,
}
