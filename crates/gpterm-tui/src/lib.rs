//! Cross-platform Ratatui Terminal User Interface frontend for GPterm.
//!
//! Renders UI-agnostic `gpterm-core` domain state with:
//! - transparent terminal background (`Color::Reset`),
//! - official MotoGP 24-bit TrueColor team/rider badges (with 256-color and `--no-color` fallbacks),
//! - full `PNG`/`JPG`/`WebP` and pure-Rust `SVG` (`resvg`) visual asset rendering via `ratatui-image`,
//! - structured `TrackWeather` cards across Live, Event, and Session views,
//! - keyboard-first navigation paired with `btop`/`htop`-style mouse interaction (`--no-mouse`
//!   opts out; `Shift + drag` preserves native terminal copy-paste).

pub mod app;
pub mod error;
pub mod images;
pub mod input;
pub mod terminal;
pub mod theme;
pub mod views;

pub use app::{
    CalendarDrill, MAX_RAM_IMAGES, MouseOutcome, NavSnapshot, PendingSelect, StandingsData, Tab,
    TuiApp, TuiOptions, ZoomTarget, names_match_fuzzy, run_tui,
};
pub use error::{TuiError, TuiResult};
pub use images::{
    PhotoCrop, decode_image_bytes, detect_image_picker, graphics_protocol_label,
    open_file_in_system_viewer, render_braille_circuit, render_braille_photo,
    render_quadrant_image,
};
pub use input::{HitAction, HitMap, NavTarget, ScrollTarget, TuiCommand, map_key_event};
pub use terminal::{FlagSafeBackend, PointerShape};
pub use theme::{ColorMode, TuiTheme};
pub use views::render;

/// Returns the display title of the terminal application.
pub const fn app_title() -> &'static str {
    "GPterm"
}

#[cfg(test)]
mod tests {
    use super::app_title;

    #[test]
    fn returns_gpterm_title() {
        assert_eq!(app_title(), "GPterm");
    }
}
