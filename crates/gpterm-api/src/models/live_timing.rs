//! Defensive DTOs for the MotoGP Timing Gateway (`GET /timing-gateway/livetiming-lite`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::models::common::{
    MeasurementUnitsDto, MediaAssetDto, deserialize_map_or_empty_seq, deserialize_null_default,
    deserialize_opt_positive_u32, deserialize_opt_string_from_any, deserialize_opt_u32_lossy,
};
use crate::types::SessionKind;

/// Live timing feed response returned by `GET /timing-gateway/livetiming-lite`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveTimingFeedDto {
    /// Active or most recent session header metadata.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub head: LiveTimingHeadDto,
    /// Map of riders keyed by order string (`"1"`, `"2"`, ...).
    #[serde(deserialize_with = "deserialize_map_or_empty_seq")]
    pub rider: BTreeMap<String, LiveTimingRiderDto>,
    /// Optional enriched event and circuit block (with official flag & circuit SVG assets).
    pub event: Option<LiveTimingEventDto>,
}

impl LiveTimingFeedDto {
    /// Returns riders sorted deterministically by `order` (falling back to `pos`).
    pub fn ordered_riders(&self) -> Vec<&LiveTimingRiderDto> {
        let mut riders: Vec<&LiveTimingRiderDto> = self.rider.values().collect();
        riders.sort_by_key(|r| (r.order.unwrap_or(u32::MAX), r.pos.unwrap_or(u32::MAX)));
        riders
    }
}

/// Header metadata in a live timing snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveTimingHeadDto {
    /// Championship/category numeric ID as string (e.g., `"3"` for MotoGP).
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub championship_id: Option<String>,
    /// Category display name (e.g., `"MotoGP"`).
    pub category: Option<String>,
    /// Circuit numeric ID as string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub circuit_id: Option<String>,
    /// Circuit display name.
    pub circuit_name: Option<String>,
    /// Event numeric ID as string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub event_id: Option<String>,
    /// Broadcast event TV title (e.g., `"VALENCIA TEST"`).
    pub event_tv_name: Option<String>,
    /// Event short code (e.g., `"VC1"`, `"THA"`).
    pub event_shortname: Option<String>,
    /// Session date string (e.g., `"01/12/2026"`).
    pub date: Option<String>,
    /// Formatted time + date string (e.g., `"13:20 - 01/12/2026"`).
    pub date_formated: Option<String>,
    /// Total race laps (`0` for timed practice/test sessions).
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub num_laps: Option<u32>,
    /// Session numeric ID as string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub session_id: Option<String>,
    /// Numeric session type code.
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub session_type: Option<u32>,
    /// Session display name (e.g., `"Session 2"`, `"Race"`).
    pub session_name: Option<String>,
    /// Session shortname (e.g., `"FP1"`, `"PR"`, `"Q2"`, `"SQ"`, `"SPR"`, `"RAC"`).
    pub session_shortname: Option<String>,
    /// Session duration string (often milliseconds or formatted clock).
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub duration: Option<String>,
    /// Remaining time or laps string.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub remaining: Option<String>,
    /// Session status code (e.g., `"S"` started/live, `"F"` finished, `"R"` red flag, `"I"` interrupted).
    pub session_status_id: Option<String>,
    /// Session status display name.
    pub session_status_name: Option<String>,
}

impl LiveTimingHeadDto {
    /// Returns the normalized, forward-compatible [`SessionKind`] derived from `session_shortname`.
    pub fn session_kind(&self) -> SessionKind {
        self.session_shortname.as_deref().map_or_else(
            || SessionKind::Other(String::new()),
            SessionKind::from_api_code,
        )
    }

    /// Returns `true` when the live timing gateway indicates an actively running session.
    pub fn is_session_live(&self) -> bool {
        self.session_status_id
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .is_some_and(|upper| matches!(upper.as_str(), "S" | "L" | "LIVE" | "STARTED"))
    }
}

/// Live timing rider telemetry row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveTimingRiderDto {
    /// Display order in the timing tower (`1`-based).
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub order: Option<u32>,
    /// Legacy numeric rider identifier.
    pub rider_id: Option<u64>,
    /// Classification status code (e.g., `"CL"`, `"NC"`, `"DNF"`).
    pub status_name: Option<String>,
    /// Classification status ID.
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub status_id: Option<String>,
    /// Racing number as string (e.g., `"20"`, `"93"`).
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub rider_number: Option<String>,
    /// Official team/rider background hex color (**note**: Timing Gateway omits leading `#`, e.g., `"e50000"`).
    pub color: Option<String>,
    /// Official foreground text hex color (**note**: Timing Gateway omits leading `#`, e.g., `"ffffff"`).
    pub text_color: Option<String>,
    /// Current classification position (`1`-based; `None` when upstream emits `-1` or `0` for `NC` riders).
    #[serde(deserialize_with = "deserialize_opt_positive_u32")]
    pub pos: Option<u32>,
    /// Short surname label for compact timing towers (e.g., `"Quartararo"`).
    pub rider_shortname: Option<String>,
    /// Rider given name.
    pub rider_name: Option<String>,
    /// Rider family name (often uppercase in live feed).
    pub rider_surname: Option<String>,
    /// Three-letter nationality code (e.g., `"FRA"`, `"ESP"`).
    pub rider_nation: Option<String>,
    /// Best lap time string (e.g., `"1'29.271"`).
    pub lap_time: Option<String>,
    /// Lap number of best lap (or current lap).
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub num_lap: Option<u32>,
    /// Most recent completed lap time string.
    pub last_lap_time: Option<String>,
    /// Total laps completed.
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub last_lap: Option<u32>,
    /// Track status flag/indicator (e.g., `"B"` in box/pit, `"O"` on track).
    pub trac_status: Option<String>,
    /// Official team name.
    pub team_name: Option<String>,
    /// Constructor/bike name (e.g., `"Honda"`, `"Ducati"`).
    pub bike_name: Option<String>,
    /// Legacy numeric constructor ID.
    #[serde(deserialize_with = "deserialize_opt_u32_lossy")]
    pub bike_id: Option<u32>,
    /// Gap to the leader (e.g., `"0.000"`, `"+0.312"`).
    pub gap_first: Option<String>,
    /// Gap to the rider immediately ahead.
    pub gap_prev: Option<String>,
    /// Whether the rider is currently in the pit lane / box.
    #[serde(deserialize_with = "deserialize_null_default")]
    pub on_pit: bool,
}

impl LiveTimingRiderDto {
    /// Returns the official background color normalized with a leading `#` (e.g., `"#e50000"`).
    pub fn normalized_color_hex(&self) -> Option<String> {
        normalize_hex(self.color.as_deref()?)
    }

    /// Returns the official foreground text color normalized with a leading `#` (e.g., `"#ffffff"`).
    pub fn normalized_text_color_hex(&self) -> Option<String> {
        normalize_hex(self.text_color.as_deref()?)
    }
}

/// Event block embedded in the live timing feed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveTimingEventDto {
    /// Broadcast event UUID.
    pub id: Option<String>,
    /// Event display name.
    pub name: Option<String>,
    /// Short event code (e.g., `"VC1"`).
    pub shortname: Option<String>,
    /// ISO-8601 start timestamp.
    pub date_start: Option<String>,
    /// ISO-8601 end timestamp.
    pub date_end: Option<String>,
    /// Event kind (e.g., `"GP"`, `"TEST"`).
    pub kind: Option<String>,
    /// Event status (e.g., `"FINISHED"`, `"LIVE"`).
    pub status: Option<String>,
    /// IANA-like timezone string (e.g., `"EUROPE/MADRID"`).
    pub time_zone: Option<String>,
    /// Season year (e.g., `2027`).
    pub season: Option<u16>,
    /// Official event hashtag (e.g., `"#VALENCIATEST"`).
    pub hashtag: Option<String>,
    /// Official event visual assets (e.g., country `FLAG`).
    #[serde(deserialize_with = "deserialize_null_default")]
    pub assets: Vec<MediaAssetDto>,
    /// Embedded circuit details and layout SVG URL.
    pub circuit: Option<LiveTimingCircuitDto>,
}

/// Circuit details embedded inside [`LiveTimingEventDto`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveTimingCircuitDto {
    /// Official circuit name.
    pub name: Option<String>,
    /// Country name.
    pub country: Option<String>,
    /// Two-letter ISO country code.
    pub iso_code: Option<String>,
    /// Optional region code.
    pub region: Option<String>,
    /// Circuit length in multiple units.
    pub length: Option<MeasurementUnitsDto>,
    /// Track width in multiple units.
    pub width: Option<MeasurementUnitsDto>,
    /// Longest straight in multiple units.
    pub longest_straight: Option<MeasurementUnitsDto>,
    /// Number of left corners (emitted as string or int).
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub left_corners: Option<String>,
    /// Number of right corners (emitted as string or int).
    #[serde(deserialize_with = "deserialize_opt_string_from_any")]
    pub right_corners: Option<String>,
    /// Official circuit layout SVG/PNG URL.
    pub asset: Option<String>,
}

fn normalize_hex(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_start_matches('#');
    if (trimmed.len() == 6 || trimmed.len() == 3) && trimmed.chars().all(|c| c.is_ascii_hexdigit())
    {
        Some(format!("#{trimmed}"))
    } else {
        None
    }
}
