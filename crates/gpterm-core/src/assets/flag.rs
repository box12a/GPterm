//! Country ISO-2 / MotoGP IOC alpha-3 code to Unicode regional indicator flag conversion.

/// Normalizes a 2-letter ISO 3166-1 alpha-2 code (e.g., `"ES"`, `"fr"`) or a 3-letter
/// MotoGP IOC nation code (e.g., `"SPA"`, `"FRA"`, `"ITA"`, `"THA"`) into an uppercase
/// 2-letter ISO code (`"ES"`, `"FR"`, `"IT"`, `"TH"`).
///
/// Returns `None` if the input is empty or unrecognized.
pub fn country_iso2(code: &str) -> Option<String> {
    let trimmed = code.trim().to_ascii_uppercase();
    match trimmed.len() {
        2 if trimmed.bytes().all(|b| b.is_ascii_uppercase()) => Some(trimmed),
        3 => ioc_to_alpha2(&trimmed).map(ToOwned::to_owned),
        _ => None,
    }
}

/// Converts a two-letter ISO 3166-1 alpha-2 code (e.g., `"ES"`, `"FR"`) or a MotoGP three-letter
/// nation code (e.g., `"SPA"`, `"FRA"`, `"ITA"`, `"THA"`) into a Unicode flag emoji (`🇪🇸`, `🇫🇷`, etc.).
///
/// Returns `None` if the code is unknown or cannot form a valid regional indicator pair.
pub fn flag_emoji_from_iso(code: &str) -> Option<String> {
    let alpha2 = country_iso2(code)?;

    let mut out = String::with_capacity(8);
    for byte in alpha2.bytes() {
        let offset = u32::from(byte - b'A');
        let regional = char::from_u32(0x1F1E6 + offset)?;
        out.push(regional);
    }
    Some(out)
}

fn ioc_to_alpha2(code: &str) -> Option<&'static str> {
    match code {
        "AND" => Some("AD"),
        "ARG" => Some("AR"),
        "AUS" => Some("AU"),
        "AUT" => Some("AT"),
        "BEL" => Some("BE"),
        "BRA" => Some("BR"),
        "CAN" => Some("CA"),
        "CHN" => Some("CN"),
        "COL" => Some("CO"),
        "CZE" => Some("CZ"),
        "DEN" | "DNK" => Some("DK"),
        "ESP" | "SPA" => Some("ES"),
        "FIN" => Some("FI"),
        "FRA" => Some("FR"),
        "GBR" | "ENG" => Some("GB"),
        "GER" | "DEU" => Some("DE"),
        "HUN" => Some("HU"),
        "INA" | "IDN" => Some("ID"),
        "IND" => Some("IN"),
        "IRL" => Some("IE"),
        "ITA" => Some("IT"),
        "JPN" => Some("JP"),
        "KAZ" => Some("KZ"),
        "MAL" | "MYS" => Some("MY"),
        "MCO" | "MON" => Some("MC"),
        "MEX" => Some("MX"),
        "NED" | "NLD" => Some("NL"),
        "NOR" => Some("NO"),
        "NZL" => Some("NZ"),
        "POL" => Some("PL"),
        "POR" | "PRT" => Some("PT"),
        "QAT" => Some("QA"),
        "RSA" | "ZAF" => Some("ZA"),
        "RSM" | "SMR" => Some("SM"),
        "SUI" | "SWI" | "CHE" => Some("CH"),
        "SWE" => Some("SE"),
        "THA" => Some("TH"),
        "TUR" => Some("TR"),
        "USA" => Some("US"),
        "VEN" => Some("VE"),
        _ => None,
    }
}
