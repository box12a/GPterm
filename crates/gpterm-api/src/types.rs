//! Strongly typed identifiers, open session classification, and HTTP caching primitives.

use std::fmt;

use bytes::Bytes;
use serde::{Deserialize, Serialize};

macro_rules! define_uuid_newtype {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Creates a new strongly typed identifier.
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Returns the underlying string slice.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Consumes the wrapper and returns the inner `String`.
            pub fn into_inner(self) -> String {
                self.0
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_uuid_newtype!(SeasonUuid, "UUID identifying a MotoGP championship season.");
define_uuid_newtype!(
    CategoryUuid,
    "UUID identifying a championship category (note: Results API and Broadcast API use distinct UUIDs linked via `legacy_id`)."
);
define_uuid_newtype!(EventUuid, "UUID identifying a Grand Prix or test event.");
define_uuid_newtype!(SessionUuid, "UUID identifying a single track session.");
define_uuid_newtype!(RiderUuid, "UUID identifying a rider.");
define_uuid_newtype!(TeamUuid, "UUID identifying a team.");
define_uuid_newtype!(
    ConstructorUuid,
    "UUID identifying a motorcycle constructor."
);
define_uuid_newtype!(CircuitUuid, "UUID identifying a racing circuit.");

/// Championship season year (e.g., `2025`, `2027`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SeasonYear(u16);

impl SeasonYear {
    /// Creates a new `SeasonYear`.
    pub const fn new(year: u16) -> Self {
        Self(year)
    }

    /// Returns the numeric year value.
    pub const fn value(self) -> u16 {
        self.0
    }
}

impl From<u16> for SeasonYear {
    fn from(year: u16) -> Self {
        Self(year)
    }
}

impl fmt::Display for SeasonYear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// HTTP `ETag` value used for conditional `If-None-Match` requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Etag(String);

impl Etag {
    /// Creates a new `Etag` header value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Returns the raw `ETag` string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for Etag {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for Etag {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl fmt::Display for Etag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Result of a conditional HTTP request supporting `ETag` / `If-None-Match`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionalResponse<T> {
    /// Server returned a fresh payload (HTTP 200).
    Fresh {
        /// Deserialized response payload.
        data: T,
        /// Optional `ETag` returned by the server for future revalidation.
        etag: Option<Etag>,
    },
    /// Server confirmed the cached version is still current (HTTP 304).
    NotModified,
}

impl<T> ConditionalResponse<T> {
    /// Returns `true` if the server returned `304 Not Modified`.
    pub const fn is_not_modified(&self) -> bool {
        matches!(self, Self::NotModified)
    }

    /// Returns a reference to the fresh payload, or `None` when `NotModified`.
    pub const fn data(&self) -> Option<&T> {
        match self {
            Self::Fresh { data, .. } => Some(data),
            Self::NotModified => None,
        }
    }

    /// Consumes the response and returns the fresh payload if present.
    pub fn into_data(self) -> Option<T> {
        match self {
            Self::Fresh { data, .. } => Some(data),
            Self::NotModified => None,
        }
    }
}

/// Binary payload returned when downloading official MotoGP visual assets (flags, circuit maps, portraits).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetPayload {
    /// Raw downloaded bytes (PNG, SVG, JPG, PDF, etc.).
    pub bytes: Bytes,
    /// Optional `Content-Type` header reported by the asset server.
    pub content_type: Option<String>,
}

/// Open, multi-era session classification supporting historical (pre-2023),
/// Sprint Era v1 (2023–2026), Sprint Era v2 (2027+ split Sprint/GP qualifying & sighting laps),
/// support classes, pre-season tests, and unknown future codes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SessionKind {
    /// Free Practice session (e.g., `FP1`, `FP2`, `FP3`, `FP4`).
    FreePractice,
    /// Timed Practice session (e.g., 2023–2026 Friday `PR` determining direct Q2 entry).
    Practice,
    /// Grand Prix Qualifying session (e.g., `Q1`, `Q2`, legacy `QP`).
    Qualifying,
    /// Dedicated Sprint Qualifying session (introduced in 2027 to set Saturday's Sprint grid).
    SprintQualifying,
    /// Tissot Sprint race (`SPR`).
    Sprint,
    /// WarmUp session (`WUP`, used in historical & 2023–2026 seasons).
    WarmUp,
    /// Grand Prix Race (`RAC`, `RAC1`, `RAC2`).
    Race,
    /// Sunday Pit Lane Sighting Laps (introduced in 2027 replacing MotoGP WarmUp).
    SightingLap,
    /// Official pre-season or post-season test session (`TEST`, `DAY1`, etc.).
    Test,
    /// Any unrecognized or future session code preserved verbatim for forward compatibility.
    Other(String),
}

impl SessionKind {
    /// Parses a raw API session type/shortname into a normalized [`SessionKind`].
    ///
    /// Handles both Results API codes (`"FP"`, `"PR"`, `"Q"`, `"SPR"`, `"WUP"`, `"RAC"`, `"SQ"`)
    /// and combined Live Timing shortnames (`"FP1"`, `"FP2"`, `"Q1"`, `"Q2"`, `"RAC1"`, `"SPQ"`).
    pub fn from_api_code(code: &str) -> Self {
        let normalized = code.trim().to_ascii_uppercase();
        match normalized.as_str() {
            "FP" | "FP1" | "FP2" | "FP3" | "FP4" | "P1" | "P2" | "P3" => Self::FreePractice,
            "PR" | "PRACTICE" => Self::Practice,
            "Q" | "Q1" | "Q2" | "QP" | "QUALIFYING" | "GPQ" | "GPQ1" | "GPQ2" => Self::Qualifying,
            "SQ" | "SPQ" | "SPRQ" | "SPRINT_QUALIFYING" | "SQ1" | "SQ2" => Self::SprintQualifying,
            "SPR" | "SPRINT" => Self::Sprint,
            "WUP" | "WU" | "WARMUP" => Self::WarmUp,
            "RAC" | "RACE" | "RAC1" | "RAC2" => Self::Race,
            "SL" | "SIGHTING" | "SIGHTING_LAP" | "PLSL" => Self::SightingLap,
            "TEST" | "TST" => Self::Test,
            _ if normalized.starts_with("FP") => Self::FreePractice,
            _ if normalized.starts_with("RAC") => Self::Race,
            _ if normalized.starts_with("TEST") => Self::Test,
            _ => Self::Other(normalized),
        }
    }

    /// Formats a compact human-readable short code combining the raw type and optional number
    /// (e.g., `type = "FP"`, `number = Some(1)` -> `"FP1"`).
    pub fn format_short_label(raw_type: &str, number: Option<u32>) -> String {
        let trimmed = raw_type.trim();
        match number {
            Some(n) if !trimmed.ends_with(|c: char| c.is_ascii_digit()) => format!("{trimmed}{n}"),
            _ => trimmed.to_owned(),
        }
    }

    /// Returns `true` if this session is a competitive race (Grand Prix or Sprint).
    pub const fn is_race(&self) -> bool {
        matches!(self, Self::Race | Self::Sprint)
    }

    /// Returns `true` if this session is a qualifying session (Grand Prix or Sprint Qualifying).
    pub const fn is_qualifying(&self) -> bool {
        matches!(self, Self::Qualifying | Self::SprintQualifying)
    }
}
