//! Shared DTO components across Results, Broadcast, and Live Timing responses.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::de::{MapAccess, SeqAccess, Visitor};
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
///
/// Deserializes defensively from either a structured Pulselive object
/// (`{"url": "...", "menu_position": 1}` on Grand Prix sessions), a bare URL string
/// (`"https://.../Classification.pdf"` on official test sessions), or `null`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DocumentFileDto {
    /// Direct URL to the official PDF/XML resource (may be empty string in Pulselive responses).
    pub url: Option<String>,
    /// Menu display ordering hint from Pulselive.
    pub menu_position: Option<u32>,
}

impl<'de> Deserialize<'de> for DocumentFileDto {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct DocumentFileVisitor;

        impl<'de> Visitor<'de> for DocumentFileVisitor {
            type Value = DocumentFileDto;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a DocumentFile object, a URL string, or null")
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(DocumentFileDto::default())
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(DocumentFileDto::default())
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
                Ok(DocumentFileDto {
                    url: Some(value.to_owned()),
                    menu_position: None,
                })
            }

            fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
                Ok(DocumentFileDto {
                    url: Some(value),
                    menu_position: None,
                })
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                Ok(DocumentFileDto::default())
            }

            fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut url = None;
                let mut menu_position = None;
                while let Some(key) = access.next_key::<String>()? {
                    match key.as_str() {
                        "url" => url = access.next_value()?,
                        "menu_position" => menu_position = access.next_value()?,
                        _ => {
                            let _ = access.next_value::<serde::de::IgnoredAny>()?;
                        }
                    }
                }
                Ok(DocumentFileDto { url, menu_position })
            }
        }

        deserializer.deserialize_any(DocumentFileVisitor)
    }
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
///
/// Uses a dedicated [`Visitor`] rather than an untagged enum so inner field deserialization errors
/// retain their exact path, line, and column diagnostics.
pub(crate) fn deserialize_map_or_empty_seq<'de, D, V>(
    deserializer: D,
) -> Result<BTreeMap<String, V>, D::Error>
where
    V: Deserialize<'de>,
    D: Deserializer<'de>,
{
    struct MapOrEmptySeqVisitor<V>(PhantomData<V>);

    impl<'de, V: Deserialize<'de>> Visitor<'de> for MapOrEmptySeqVisitor<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a JSON object map, an empty array, or null")
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(BTreeMap::new())
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(BTreeMap::new())
        }

        fn visit_some<D2>(self, deserializer: D2) -> Result<Self::Value, D2::Error>
        where
            D2: Deserializer<'de>,
        {
            deserializer.deserialize_any(self)
        }

        fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut skipped = 0_usize;
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
                skipped += 1;
            }
            if skipped > 0 {
                tracing::debug!(
                    skipped,
                    "unexpected non-empty JSON array where map was expected; defaulting to empty map"
                );
            }
            Ok(BTreeMap::new())
        }

        fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut map = BTreeMap::new();
            while let Some((key, value)) = access.next_entry::<String, V>()? {
                map.insert(key, value);
            }
            Ok(map)
        }
    }

    deserializer.deserialize_any(MapOrEmptySeqVisitor(PhantomData))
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

/// Deserializes a non-negative `u32`, mapping negative sentinel values (e.g., `-1` for unclassified
/// riders in Timing Gateway) or empty strings cleanly to `None`.
pub(crate) fn deserialize_opt_u32_lossy<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntOrString {
        Int(i64),
        Uint(u64),
        Str(String),
    }

    let opt = Option::<IntOrString>::deserialize(deserializer)?;
    Ok(opt.and_then(|value| match value {
        IntOrString::Int(i) => u32::try_from(i).ok(),
        IntOrString::Uint(u) => u32::try_from(u).ok(),
        IntOrString::Str(s) => s
            .trim()
            .parse::<i64>()
            .ok()
            .and_then(|i| u32::try_from(i).ok()),
    }))
}

/// Deserializes a strictly positive `u32` (`>= 1`), mapping `<= 0` sentinels (such as `pos: -1`
/// or `pos: 0` for `NC` / `DNF` riders) cleanly to `None`.
pub(crate) fn deserialize_opt_positive_u32<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(deserialize_opt_u32_lossy(deserializer)?.filter(|&v| v > 0))
}

/// Deserializes an optional `u16` from either a JSON integer or a string (e.g., `"2026"`).
pub(crate) fn deserialize_opt_u16_lossy<'de, D>(deserializer: D) -> Result<Option<u16>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(deserialize_opt_u32_lossy(deserializer)?.and_then(|v| u16::try_from(v).ok()))
}
