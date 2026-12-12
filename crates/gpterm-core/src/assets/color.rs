//! Official MotoGP hex color parsing, luminance-based contrast calculation, and 256-color fallback.

use std::fmt;

use serde::{Deserialize, Serialize};

/// 24-bit RGB color normalized from official MotoGP API hex strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RgbColor {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
}

impl RgbColor {
    /// Pure white (`#ffffff`).
    pub const WHITE: Self = Self::new(255, 255, 255);

    /// Dark charcoal foreground (`#181818`) for bright MotoGP team colors (e.g., VR46 neon yellow).
    pub const DARK_TEXT: Self = Self::new(24, 24, 24);

    /// Creates a new `RgbColor`.
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses `#rrggbb`, `rrggbb`, `#rgb`, or `rgb` hex strings defensively.
    ///
    /// Returns `None` on invalid lengths or non-hexadecimal characters without panicking.
    pub fn parse_hex(raw: &str) -> Option<Self> {
        let hex = raw.trim().trim_start_matches('#');
        if !hex.is_ascii() {
            return None;
        }
        match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::new(r, g, b))
            }
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
                Some(Self::new(r * 17, g * 17, b * 17))
            }
            _ => None,
        }
    }

    /// Formats the color as lowercase `#rrggbb`.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Computes approximate sRGB relative luminance (`0.0..=1.0`) per WCAG guidelines.
    pub fn relative_luminance(self) -> f64 {
        fn linearize(channel: u8) -> f64 {
            let srgb = f64::from(channel) / 255.0;
            if srgb <= 0.03928 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linearize(self.r) + 0.7152 * linearize(self.g) + 0.0722 * linearize(self.b)
    }

    /// Returns either [`Self::DARK_TEXT`] or [`Self::WHITE`] for optimal legibility on `self` as background.
    #[must_use]
    pub fn contrasting_foreground(self) -> Self {
        if self.relative_luminance() > 0.36 {
            Self::DARK_TEXT
        } else {
            Self::WHITE
        }
    }

    /// Maps this 24-bit RGB color to the closest xterm 256-color palette index (`16..=231` color cube).
    pub fn to_ansi_256(self) -> u8 {
        let r = (u16::from(self.r) * 5 + 127) / 255;
        let g = (u16::from(self.g) * 5 + 127) / 255;
        let b = (u16::from(self.b) * 5 + 127) / 255;
        let index = 16 + 36 * r + 6 * g + b;
        u8::try_from(index).unwrap_or(15)
    }
}

impl fmt::Display for RgbColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// Official background + foreground color pair for a MotoGP team, constructor, or rider badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OfficialColorPair {
    /// Primary brand/team color (background for badges, accent for rider names).
    pub background: RgbColor,
    /// Legible foreground text color over `background`.
    pub foreground: RgbColor,
}

impl OfficialColorPair {
    /// Builds a color pair from optional API hex strings, deriving a contrasting foreground when omitted.
    pub fn from_api_hex(bg: Option<&str>, fg: Option<&str>) -> Option<Self> {
        let background = bg.and_then(RgbColor::parse_hex)?;
        let foreground = fg
            .and_then(RgbColor::parse_hex)
            .unwrap_or_else(|| background.contrasting_foreground());
        Some(Self {
            background,
            foreground,
        })
    }
}
