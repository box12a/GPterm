//! Transparent-background MotoGP TUI theme with official 24-bit TrueColor support,
//! automatic 256-color fallback, and `--no-color` / `NO_COLOR` compliance.

use gpterm_core::{NonClassifiedGroup, OfficialColorPair, RgbColor};
use ratatui::style::{Color, Modifier, Style};

/// Active color rendering capability for [`TuiTheme`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    /// 24-bit TrueColor (`Color::Rgb`).
    TrueColor,
    /// 256-color indexed palette (`Color::Indexed`).
    Ansi256,
    /// Monochrome / no ANSI colors (`--no-color` or `NO_COLOR`).
    Monochrome,
}

impl ColorMode {
    /// Detects the appropriate [`ColorMode`] from user preference and environment variables.
    pub fn detect(use_colors: bool) -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some();
        let colorterm = std::env::var("COLORTERM").unwrap_or_default();
        let term = std::env::var("TERM").unwrap_or_default();
        let term_program = std::env::var("TERM_PROGRAM").unwrap_or_default();
        let has_wt_session = std::env::var_os("WT_SESSION").is_some();
        Self::detect_from_env(
            use_colors,
            no_color,
            &colorterm,
            &term,
            &term_program,
            has_wt_session,
        )
    }

    /// Pure deterministic helper resolving [`ColorMode`] from terminal capability environment
    /// variables across Linux, Windows Terminal, macOS (`Terminal.app` vs `iTerm2`), and BSD.
    #[must_use]
    pub fn detect_from_env(
        use_colors: bool,
        no_color: bool,
        colorterm: &str,
        term: &str,
        term_program: &str,
        has_wt_session: bool,
    ) -> Self {
        if !use_colors || no_color {
            return Self::Monochrome;
        }
        // macOS built-in Terminal.app reports TERM=xterm-256color but lacks 24-bit TrueColor support.
        if term_program.eq_ignore_ascii_case("Apple_Terminal") {
            return Self::Ansi256;
        }
        let colorterm = colorterm.to_ascii_lowercase();
        let term = term.to_ascii_lowercase();
        if has_wt_session
            || colorterm.contains("truecolor")
            || colorterm.contains("24bit")
            || term.contains("direct")
            || term.contains("kitty")
            || term.contains("wezterm")
            || term.contains("ghostty")
            || term.contains("alacritty")
            || term.contains("foot")
            || term.contains("rio")
            || term.contains("xterm-256color")
        {
            Self::TrueColor
        } else {
            Self::Ansi256
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ColorMode;

    #[test]
    fn color_mode_detect_handles_windows_terminal_apple_terminal_foot_rio_and_no_color() {
        // Windows Terminal sets WT_SESSION while leaving TERM/COLORTERM empty
        assert_eq!(
            ColorMode::detect_from_env(true, false, "", "", "", true),
            ColorMode::TrueColor
        );
        // macOS Terminal.app advertises xterm-256color but only supports 256-color palette
        assert_eq!(
            ColorMode::detect_from_env(true, false, "", "xterm-256color", "Apple_Terminal", false),
            ColorMode::Ansi256
        );
        // Foot and Rio terminals support 24-bit TrueColor
        assert_eq!(
            ColorMode::detect_from_env(true, false, "", "foot", "", false),
            ColorMode::TrueColor
        );
        assert_eq!(
            ColorMode::detect_from_env(true, false, "", "rio", "", false),
            ColorMode::TrueColor
        );
        // NO_COLOR and --no-color always force Monochrome
        assert_eq!(
            ColorMode::detect_from_env(true, true, "truecolor", "xterm-kitty", "", true),
            ColorMode::Monochrome
        );
        assert_eq!(
            ColorMode::detect_from_env(false, false, "truecolor", "xterm-kitty", "", true),
            ColorMode::Monochrome
        );
        // Generic dumb/ansi terminal falls back to Ansi256
        assert_eq!(
            ColorMode::detect_from_env(true, false, "", "vt100", "", false),
            ColorMode::Ansi256
        );
    }
}

/// Visual styling helper respecting the user's terminal transparency and official MotoGP colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuiTheme {
    mode: ColorMode,
}

impl TuiTheme {
    /// MotoGP signature crimson red (`#e10600`).
    pub const MOTOGP_RED: RgbColor = RgbColor::new(225, 6, 0);
    /// Crisp live green indicator (`#22c55e`).
    pub const LIVE_GREEN: RgbColor = RgbColor::new(34, 197, 94);
    /// Amber warning / wet track / pit accent (`#f59e0b`).
    pub const AMBER: RgbColor = RgbColor::new(245, 158, 11);
    /// High-contrast neutral silver-slate pill for finished sessions (`#cbd5e1`).
    pub const FINISHED_SLATE: RgbColor = RgbColor::new(203, 213, 225);
    /// Cool sky cyan for headers and cutoffs (`#38bdf8`).
    pub const SKY_CYAN: RgbColor = RgbColor::new(56, 189, 248);

    /// Creates a theme configured with a specific [`ColorMode`].
    pub const fn new(mode: ColorMode) -> Self {
        Self { mode }
    }

    /// Creates a theme by auto-detecting terminal color capabilities.
    pub fn detect(use_colors: bool) -> Self {
        Self::new(ColorMode::detect(use_colors))
    }

    /// Returns the active [`ColorMode`].
    pub const fn mode(self) -> ColorMode {
        self.mode
    }

    /// Maps an [`RgbColor`] into a Ratatui [`Color`] respecting [`ColorMode`].
    pub fn rgb(self, color: RgbColor) -> Color {
        match self.mode {
            ColorMode::TrueColor => Color::Rgb(color.r, color.g, color.b),
            ColorMode::Ansi256 => Color::Indexed(color.to_ansi_256()),
            ColorMode::Monochrome => Color::Reset,
        }
    }

    /// Base style preserving the user's transparent terminal background (`Color::Reset`).
    pub const fn base(self) -> Style {
        Style::new().bg(Color::Reset)
    }

    /// Border style for active or standard panels.
    pub fn border(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new(),
            _ => Style::new().fg(Color::DarkGray),
        }
    }

    /// Highlighted border style for popups and focal panels.
    pub fn accent_border(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new().fg(self.rgb(Self::MOTOGP_RED)),
        }
    }

    /// Primary MotoGP brand header title style.
    pub fn brand_title(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new()
                .fg(self.rgb(Self::MOTOGP_RED))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Style for the active navigation tab.
    pub fn active_tab(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .bg(self.rgb(Self::MOTOGP_RED))
                .fg(self.rgb(RgbColor::WHITE))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Style for inactive navigation tabs.
    pub const fn inactive_tab(self) -> Style {
        Style::new().fg(Color::Gray)
    }

    /// Style for mouse-hovered clickable items (tabs, sub-tabs, visual controls, footer buttons).
    pub fn hover_item(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .bg(self.rgb(RgbColor::new(52, 58, 72)))
                .fg(self.rgb(RgbColor::WHITE))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Subtle underlined link style for clickable cross-view items inside `Details & Visuals`.
    pub fn detail_link(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::UNDERLINED),
            _ => Style::new()
                .fg(self.rgb(Self::SKY_CYAN))
                .add_modifier(Modifier::UNDERLINED),
        }
    }

    /// Style for active sub-tabs (e.g., Standings sub-tabs).
    pub fn active_sub_tab(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::UNDERLINED),
            _ => Style::new()
                .fg(self.rgb(Self::SKY_CYAN))
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::UNDERLINED),
        }
    }

    /// Style for table column headers.
    pub fn table_header(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new()
                .fg(self.rgb(Self::SKY_CYAN))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Style for the currently selected table row.
    pub fn selected_row(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
        }
    }

    /// Subtle background tint for a mouse-hovered (non-selected) table row, clearly distinct from
    /// [`Self::selected_row`] while preserving official MotoGP racing badges and accent bars.
    pub fn hover_row(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::UNDERLINED),
            _ => Style::new().bg(self.rgb(RgbColor::new(38, 43, 54))),
        }
    }

    /// Subtle muted/secondary metadata style.
    pub const fn muted(self) -> Style {
        Style::new().fg(Color::DarkGray)
    }

    /// Style for an official MotoGP badge (racing number or team swatch) using API colors.
    pub fn official_badge(self, pair: Option<OfficialColorPair>) -> Style {
        match (self.mode, pair) {
            (ColorMode::Monochrome, _) | (_, None) => Style::new().add_modifier(Modifier::BOLD),
            (_, Some(p)) => Style::new()
                .bg(self.rgb(p.background))
                .fg(self.rgb(p.foreground))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Style for an official MotoGP foreground accent (team color bar `▎`).
    pub fn official_accent(self, pair: Option<OfficialColorPair>) -> Style {
        match (self.mode, pair) {
            (ColorMode::Monochrome, _) | (_, None) => Style::new(),
            (_, Some(p)) => Style::new().fg(self.rgb(p.background)),
        }
    }

    /// Style for a `LIVE` status badge.
    pub fn live_badge(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .bg(self.rgb(Self::LIVE_GREEN))
                .fg(self.rgb(RgbColor::DARK_TEXT))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// High-contrast pill badge for `FINISHED` sessions (clearly distinct from active live timing).
    pub fn finished_badge(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .bg(self.rgb(Self::FINISHED_SLATE))
                .fg(self.rgb(RgbColor::DARK_TEXT))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// High-contrast MotoGP crimson pill badge for `RED FLAG` sessions.
    pub fn red_flag_badge(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .bg(self.rgb(Self::MOTOGP_RED))
                .fg(self.rgb(RgbColor::WHITE))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// High-contrast amber pill badge for `INTERRUPTED` or `DELAYED` sessions.
    pub fn warning_pill_badge(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new()
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .bg(self.rgb(Self::AMBER))
                .fg(self.rgb(RgbColor::DARK_TEXT))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Style for `PIT`, `WET`, or warning badges.
    pub fn warning_badge(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new()
                .fg(self.rgb(Self::AMBER))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Style for qualifying cutoff lines (`Top 10 -> Q2`, `Top 12 -> Q2`).
    pub fn cutoff_line(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new()
                .fg(self.rgb(Self::SKY_CYAN))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Subtle dimmed style for non-classified (`DNF` / `NC` / `DNS` / `DSQ`) rider rows.
    pub const fn dimmed_row(self) -> Style {
        Style::new().add_modifier(Modifier::DIM)
    }

    /// Style for non-classified rider group section dividers (`DNF`, `NC`, `DNS`, `DSQ`).
    pub fn non_classified_header(self, group: NonClassifiedGroup) -> Style {
        match (self.mode, group) {
            (ColorMode::Monochrome, _) => Style::new().add_modifier(Modifier::BOLD),
            (_, NonClassifiedGroup::Dnf | NonClassifiedGroup::Dsq) => Style::new()
                .fg(self.rgb(Self::AMBER))
                .add_modifier(Modifier::BOLD),
            (_, NonClassifiedGroup::NotClassified | NonClassifiedGroup::Dns) => Style::new()
                .fg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Style for error banners.
    pub fn error_banner(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::REVERSED),
            _ => Style::new()
                .fg(self.rgb(Self::MOTOGP_RED))
                .add_modifier(Modifier::BOLD),
        }
    }

    /// Highlighted red style for the Live footer `Space Manual` indicator when auto-refresh is paused.
    pub fn manual_refresh_indicator(self) -> Style {
        match self.mode {
            ColorMode::Monochrome => Style::new().add_modifier(Modifier::BOLD),
            _ => Style::new()
                .fg(self.rgb(Self::MOTOGP_RED))
                .add_modifier(Modifier::BOLD),
        }
    }
}
