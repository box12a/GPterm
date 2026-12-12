//! Stdout formatting modules (`table` with TrueColor ANSI, `json`, `csv`).

pub mod ansi;
pub mod csv_out;
pub mod json_out;
pub mod table;

use gpterm_core::{Locale, OutputFormat};

/// Rendering context shared across all CLI stdout formatters.
#[derive(Debug, Clone, Copy)]
pub struct RenderContext {
    /// Active UI locale (`en` or `fr`).
    pub locale: Locale,
    /// Selected output format (`Table`, `Json`, `Csv`).
    pub format: OutputFormat,
    /// Whether TrueColor ANSI escape codes should be emitted.
    pub use_color: bool,
}
