//! Shared DTO components across Results, Broadcast, and Live Timing responses.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

/// Country metadata returned across Results and Broadcast endpoints.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CountryDto {
    /// Two-letter ISO 3166-1 alpha-2 country code (e.g., `"ES"`, `"TH"`, `"FR"`).
    pub iso: Option<String>,
    /// Human-readable English country name (e.g., `"Spain"`).
    pub name: Option<String>,
    /// Optional regional ISO code (e.g., `"VC"` for Valencia).
    pub region_iso: Option<String>,
    /// Official SVG/PNG flag URL when provided by the Broadcast API.
    pub flag: Option<String>,
}

/// Official file/document link entry (e.g., Classification PDF, Analysis PDF).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocumentFileDto {
    /// Direct URL to the official PDF/XML resource (may be empty string in Pulselive responses).
    pub url: Option<String>,
    /// Menu display ordering hint from Pulselive.
    pub menu_position: Option<u32>,
}

impl DocumentFileDto {
    /// Returns the URL only when it is present and non-empty.
    pub fn non_empty_url(&self) -> Option<&str> {
        self.url.as_deref().map(str::trim).filter(|u| !u.is_empty())
    }
}

/// Visual media asset entry embedded in Broadcast events and Live Timing payloads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaAssetDto {
    /// Optional asset UUID.
    pub id: Option<String>,
    /// Optional asset filename.
    pub name: Option<String>,
    /// Asset kind (e.g., `"FLAG"`, `"BACKGROUND"`, `"TOP"`, `"INFO"`).
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Optional resolution qualifier (e.g., `"@1x"`, `"@2x"`, `"@3x"`).
    pub quality: Option<String>,
    /// Direct URL to the official image/SVG resource.
    pub path: Option<String>,
    /// MIME/format label (e.g., `"SVG"`, `"JPG"`, `"PNG"`).
    pub mimetype: Option<String>,
}

/// Distance/dimension representation returned in multiple measurement units.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeasurementUnitsDto {
    /// Value in meters.
    pub meters: Option<f64>,
    /// Value in kilometers (note Pulselive's camelCase `"kiloMeters"`).
    #[serde(rename = "kiloMeters")]
    pub kilometers: Option<f64>,
    /// Value in miles.
    pub miles: Option<f64>,
    /// Value in feet.
    pub feet: Option<f64>,
}

/// Deserializes a value that may be explicitly `null` in Pulselive responses by falling back to `T::default()`.
pub(crate) fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    let opt = Option::<T>::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

/// Deserializes a JSON map that Pulselive's backend may alternatively emit as `null` or an empty array `[]`.
pub(crate) fn deserialize_map_or_empty_seq<'de, D, V>(
    deserializer: D,
) -> Result<BTreeMap<String, V>, D::Error>
where
    V: Deserialize<'de>,
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum MapOrSeq<V> {
        Map(BTreeMap<String, V>),
        EmptySeq(Vec<serde_json::Value>),
    }

    let opt = Option::<MapOrSeq<V>>::deserialize(deserializer)?;
    Ok(match opt {
        Some(MapOrSeq::Map(map)) => map,
        Some(MapOrSeq::EmptySeq(seq)) => {
            if !seq.is_empty() {
                tracing::debug!(
                    len = seq.len(),
                    "unexpected non-empty JSON array where map was expected; defaulting to empty map"
                );
            }
            BTreeMap::new()
        }
        None => BTreeMap::new(),
    })
}

/// Deserializes a value that Pulselive may emit as either a JSON number or a quoted string.
pub(crate) fn deserialize_opt_string_from_any<'de, D>(
    deserializer: D,
) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrNum {
        Str(String),
        Int(i64),
        Uint(u64),
        Float(f64),
    }

    let opt = Option::<StringOrNum>::deserialize(deserializer)?;
    Ok(opt.map(|value| match value {
        StringOrNum::Str(s) => s,
        StringOrNum::Int(i) => i.to_string(),
        StringOrNum::Uint(u) => u.to_string(),
        StringOrNum::Float(f) => f.to_string(),
    }))
}

/// Deserializes an optional `f64` that Pulselive may emit as either a number or a numeric string.
pub(crate) fn deserialize_opt_f64_from_any<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum NumOrString {
        Float(f64),
        Int(i64),
        Str(String),
    }

    let opt = Option::<NumOrString>::deserialize(deserializer)?;
    Ok(opt.and_then(|value| match value {
        NumOrString::Float(f) => Some(f),
        NumOrString::Int(i) =>
        {
            #[allow(clippy::cast_precision_loss)]
            Some(i as f64)
        }
        NumOrString::Str(s) => s.trim().parse::<f64>().ok(),
    }))
}
