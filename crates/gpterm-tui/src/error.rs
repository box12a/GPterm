//! Error types for the `gpterm-tui` Ratatui terminal frontend.

use gpterm_core::CoreError;
use thiserror::Error;

/// Result alias for `gpterm-tui` operations.
pub type TuiResult<T> = Result<T, TuiError>;

/// Recoverable errors surfaced by the terminal frontend.
#[derive(Debug, Error)]
pub enum TuiError {
    /// Terminal I/O failure (raw mode, alternate screen, event polling, or rendering).
    #[error("terminal I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Domain or API failure propagated from `gpterm-core`.
    #[error("core error: {0}")]
    Core(#[from] CoreError),

    /// Failure decoding a PNG/JPG/WebP or SVG visual asset.
    #[error("image decode error: {0}")]
    ImageDecode(String),

    /// Failure launching the operating system's default viewer for a cached visual asset.
    #[error("external viewer error: {0}")]
    ExternalViewer(String),
}
