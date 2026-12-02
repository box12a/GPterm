//! Ratatui view renderers for all GPterm tabs, detail/weather panels, and help overlay.

pub mod calendar;
pub mod help;
pub mod live;
pub mod riders;
pub mod standings;
pub mod teams;

use gpterm_core::{TextKey, TrackWeather, country_iso2};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Tabs, Wrap};
use ratatui_image::{Resize, StatefulImage};

use crate::app::{Tab, TuiApp};

/// Minimum terminal width required to show the adaptive right-hand detail/visual/weather panel.
pub const SIDE_PANEL_MIN_WIDTH: u16 = 110;

/// Uniform horizontal spacing (in cells) between adjacent table columns.
pub const TABLE_COL_SPACING: u16 = 2;

/// Renders the entire GPterm TUI frame (header tabs, active view, footer bar, optional help overlay).
pub fn render(frame: &mut Frame<'_>, app: &mut TuiApp) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(2),
        ])
        .split(area);

    render_header(frame, chunks[0], app);

    match app.active_tab {
        Tab::Live => live::render(frame, chunks[1], app),
        Tab::Standings => standings::render(frame, chunks[1], app),
        Tab::Calendar => calendar::render(frame, chunks[1], app),
        Tab::Riders => riders::render(frame, chunks[1], app),
        Tab::Teams => teams::render(frame, chunks[1], app),
    }

    render_footer(frame, chunks[2], app);

    if app.show_help {
        help::render(frame, area, app);
    }
}

fn render_header(frame: &mut Frame<'_>, area: Rect, app: &TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let titles: Vec<Line<'_>> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| Line::from(format!(" {} {} ", i + 1, locale.t(tab.label_key()))))
        .collect();

    let selected = Tab::ALL
        .iter()
        .position(|t| *t == app.active_tab)
        .unwrap_or(0);

    let season_label = app
        .resolved_season_year
        .or(app.selected_season)
        .map_or_else(|| "—".to_owned(), |y| y.to_string());
    let status_suffix = if app.is_loading {
        format!(" • {}", locale.t(TextKey::StatusLoading))
    } else {
        String::new()
    };

    let right_title = format!(
        " {} • {} • {} {} ",
        season_label,
        app.selected_category.to_uppercase(),
        locale.code().to_uppercase(),
        status_suffix
    );

    let tabs = Tabs::new(titles)
        .select(selected)
        .style(theme.base().patch(theme.inactive_tab()))
        .highlight_style(theme.active_tab())
        .divider(Span::styled("│", theme.muted()))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base())
                .title(Span::styled(" GPterm ", theme.brand_title()))
                .title_top(Line::from(Span::styled(right_title, theme.muted())).right_aligned()),
        );

    frame.render_widget(tabs, area);
}

fn render_footer(frame: &mut Frame<'_>, area: Rect, app: &TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let lines = if let Some(err) = &app.last_error {
        vec![
            Line::from(Span::styled(
                format!(
                    " ! {}",
                    truncate_with_ellipsis(err, area.width.saturating_sub(4))
                ),
                theme.error_banner(),
            )),
            Line::from(Span::styled(
                format!(" {}", locale.t(TextKey::HelpFooterBar)),
                theme.muted(),
            )),
        ]
    } else {
        vec![
            Line::from(Span::styled(
                format!(" {}", locale.t(TextKey::HelpFooterBar)),
                theme.muted(),
            )),
            Line::default(),
        ]
    };

    let paragraph = Paragraph::new(lines).style(theme.base());
    frame.render_widget(paragraph, area);
}

/// Splits `area` into `(main_area, Some(side_area))` when terminal width >= [`SIDE_PANEL_MIN_WIDTH`].
pub fn split_main_and_side(area: Rect) -> (Rect, Option<Rect>) {
    if area.width >= SIDE_PANEL_MIN_WIDTH {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
            .split(area);
        (chunks[0], Some(chunks[1]))
    } else {
        (area, None)
    }
}

/// Resolves exact rendered column widths inside a bordered `Table` using [`TABLE_COL_SPACING`].
pub fn resolve_table_col_widths(table_area: Rect, constraints: &[Constraint]) -> Vec<u16> {
    let inner_width = table_area.width.saturating_sub(2);
    let row_area = Rect::new(0, 0, inner_width, 1);
    Layout::horizontal(constraints)
        .spacing(TABLE_COL_SPACING)
        .split(row_area)
        .iter()
        .map(|r| r.width)
        .collect()
}

/// Truncates `text` cleanly to fit within `max_width` cells, appending `'…'` when clipped.
pub fn truncate_with_ellipsis(text: &str, max_width: u16) -> String {
    let limit = usize::from(max_width);
    if limit == 0 {
        return String::new();
    }
    let char_count = text.chars().count();
    if char_count <= limit {
        return text.to_owned();
    }
    if limit == 1 {
        return "…".to_owned();
    }
    let mut truncated: String = text.chars().take(limit - 1).collect();
    // Avoid ugly trailing whitespace right before the ellipsis.
    while truncated.ends_with(' ') && truncated.len() > 1 {
        truncated.pop();
    }
    truncated.push('…');
    truncated
}

/// Formats an ISO-2 or MotoGP IOC-3 country code into a fixed-width ASCII tag (`"[ES] "`, `"[FR] "`).
///
/// Using pure ASCII tags in TUI tables guarantees identical column widths across every terminal
/// emulator and font configuration (avoiding regional-indicator emoji width drift).
pub fn format_country_tag(code: Option<&str>) -> String {
    match code.and_then(country_iso2) {
        Some(iso) => format!("[{iso}] "),
        None => String::new(),
    }
}

/// Formats a compact, width-safe single-line [`TrackWeather`] summary without emoji variation selectors.
pub fn format_weather_compact(weather: &TrackWeather) -> String {
    let mut parts = Vec::new();
    if let Some(w) = &weather.weather {
        parts.push(w.clone());
    }
    if let Some(t) = &weather.track {
        parts.push(t.clone());
    }
    if let Some(a) = &weather.air_temp {
        parts.push(format!("Air {a}"));
    }
    if let Some(g) = &weather.ground_temp {
        parts.push(format!("Track {g}"));
    }
    if let Some(h) = &weather.humidity {
        parts.push(h.clone());
    }
    parts.join(" • ")
}

/// Renders a visual asset (PNG/JPG/SVG) inside `area` when enabled and decoded, or a clean placeholder.
pub fn render_image_box(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
) {
    if area.height < 3 || area.width < 6 {
        return;
    }
    let theme = app.theme;
    let locale = app.locale;

    if !app.show_images {
        let note = Paragraph::new(Line::from(Span::styled(
            locale.t(TextKey::MsgImagesDisabled),
            theme.muted(),
        )))
        .style(theme.base())
        .wrap(Wrap { trim: true });
        frame.render_widget(note, area);
        return;
    }

    if let Some(asset_url) = url
        && let Some(proto) = app.images.get_mut(asset_url)
    {
        let widget = StatefulImage::default().resize(Resize::Fit(None));
        frame.render_stateful_widget(widget, area, proto);
        return;
    }

    let caption = if url.is_some() {
        format!("{fallback_caption} ({})", locale.t(TextKey::StatusLoading))
    } else {
        fallback_caption.to_owned()
    };
    let placeholder = Paragraph::new(Line::from(Span::styled(caption, theme.muted())))
        .style(theme.base())
        .wrap(Wrap { trim: true });
    frame.render_widget(placeholder, area);
}

/// Builds localized styled lines for a structured [`TrackWeather`] card.
pub fn weather_detail_lines(app: &TuiApp, weather: &TrackWeather) -> Vec<Line<'static>> {
    let locale = app.locale;
    let theme = app.theme;
    let mut lines = Vec::new();

    lines.push(Line::from(Span::styled(
        locale.t(TextKey::WeatherTitle).to_owned(),
        theme.table_header(),
    )));

    if let Some(sky) = &weather.weather {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherSky)),
                theme.muted(),
            ),
            Span::raw(sky.clone()),
        ]));
    }
    if let Some(track) = &weather.track {
        let is_wet = track.to_ascii_lowercase().contains("wet");
        let style = if is_wet {
            theme.warning_badge()
        } else {
            theme.base().add_modifier(Modifier::BOLD)
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherTrack)),
                theme.muted(),
            ),
            Span::styled(track.clone(), style),
        ]));
    }
    if let Some(air) = &weather.air_temp {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherAir)),
                theme.muted(),
            ),
            Span::raw(air.clone()),
        ]));
    }
    if let Some(asphalt) = &weather.ground_temp {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherAsphalt)),
                theme.muted(),
            ),
            Span::raw(asphalt.clone()),
        ]));
    }
    if let Some(humidity) = &weather.humidity {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherHumidity)),
                theme.muted(),
            ),
            Span::raw(humidity.clone()),
        ]));
    }

    lines
}
