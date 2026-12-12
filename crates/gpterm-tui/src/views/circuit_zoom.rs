//! Centered fullscreen visual zoom popup (`z`) supporting:
//! - official circuit maps (native Kitty/Sixel/iTerm2 HD pixels or 2×4 colored Unicode Braille)
//!   with official marker legend and circuit technical specifications, and
//! - official rider portraits and team photos (native HD pixels or dual-color 2×4 Unicode Braille).

use gpterm_core::{CircuitSpecs, Locale, RgbColor, TextKey};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::app::{TuiApp, ZoomTarget};
use crate::images::PhotoCrop;
use crate::theme::TuiTheme;
use crate::views::{render_circuit_image_box, render_photo_box};

/// Renders the centered zoomed visual popup (circuit map, rider portrait, or team photo).
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let popup = centered_rect(96, 94, area);
    app.hit_map.set_active_popup(popup);
    frame.render_widget(Clear, popup);

    let Some(target) = app.active_zoom_target() else {
        return;
    };

    match target {
        ZoomTarget::Circuit { url, name, specs } => {
            render_circuit_zoom(frame, popup, app, url.as_deref(), &name, specs.as_ref());
        }
        ZoomTarget::Photo {
            url,
            title,
            subtitle,
        } => {
            render_photo_zoom(frame, popup, app, &url, &title, subtitle.as_deref());
        }
    }
}

fn render_circuit_zoom(
    frame: &mut Frame<'_>,
    popup: Rect,
    app: &mut TuiApp,
    circuit_url: Option<&str>,
    circuit_name: &str,
    specs: Option<&CircuitSpecs>,
) {
    let locale = app.locale;
    let theme = app.theme;
    let use_braille = app.use_braille_circuits;
    let title = if circuit_name.is_empty() {
        format!(" {} ", locale.t(TextKey::CircuitZoomTitle))
    } else {
        format!(
            " {} — {} ",
            circuit_name,
            locale.t(TextKey::CircuitZoomTitle)
        )
    };

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.accent_border())
        .style(theme.base())
        .title(Span::styled(title, theme.brand_title()));
    let inner = outer.inner(popup);
    frame.render_widget(outer, popup);

    let footer_h = if specs.is_some() { 5 } else { 4 };
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(footer_h)])
        .split(inner);

    render_circuit_image_box(frame, sections[0], app, circuit_url, circuit_name);

    let legend_lines = build_legend_lines(locale, theme, use_braille);

    if let Some(circuit_specs) = specs
        && sections[1].width >= 60
    {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(sections[1]);

        frame.render_widget(
            Paragraph::new(legend_lines)
                .style(theme.base())
                .wrap(Wrap { trim: true }),
            cols[0],
        );
        frame.render_widget(
            Paragraph::new(build_specs_lines(locale, theme, circuit_specs))
                .style(theme.base())
                .wrap(Wrap { trim: true }),
            cols[1],
        );
    } else {
        let mut combined = legend_lines;
        if let Some(circuit_specs) = specs {
            combined.extend(build_specs_lines(locale, theme, circuit_specs));
        }
        frame.render_widget(
            Paragraph::new(combined)
                .style(theme.base())
                .wrap(Wrap { trim: true }),
            sections[1],
        );
    }
}

fn render_photo_zoom(
    frame: &mut Frame<'_>,
    popup: Rect,
    app: &mut TuiApp,
    photo_url: &str,
    subject: &str,
    subtitle: Option<&str>,
) {
    let locale = app.locale;
    let theme = app.theme;
    let title = format!(" {} — {} ", subject, locale.t(TextKey::PhotoZoomTitle));

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.accent_border())
        .style(theme.base())
        .title(Span::styled(title, theme.brand_title()));
    let inner = outer.inner(popup);
    frame.render_widget(outer, popup);

    let footer_h = if subtitle.is_some() { 2 } else { 1 };
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(footer_h)])
        .split(inner);

    render_photo_box(
        frame,
        sections[0],
        app,
        Some(photo_url),
        subject,
        PhotoCrop::Full,
        false,
    );

    let mut caption = vec![Line::from(Span::styled(
        format!(" {subject}"),
        theme.table_header(),
    ))];
    if let Some(sub) = subtitle {
        caption.push(Line::from(Span::styled(format!(" {sub}"), theme.muted())));
    }
    frame.render_widget(Paragraph::new(caption).style(theme.base()), sections[1]);
}

fn build_legend_lines(locale: Locale, theme: TuiTheme, use_braille: bool) -> Vec<Line<'static>> {
    let red = Style::new().fg(theme.rgb(RgbColor::new(235, 38, 32)));
    let white = Style::new().fg(theme.rgb(RgbColor::new(245, 245, 245)));
    let gray = theme.muted();

    let mut lines = vec![
        Line::from(vec![
            Span::raw("  "),
            Span::styled("■ ", red),
            Span::raw(locale.t(TextKey::LegendFullFinish)),
        ]),
        Line::from(vec![
            Span::raw("  "),
            Span::styled("■ ", white),
            Span::raw(locale.t(TextKey::LegendFullSpeed)),
        ]),
    ];
    // Turn-number circles are intentionally stripped in Braille mode to keep the track crisp;
    // keep the legend entry on native HD pixel terminals (Kitty / Sixel / iTerm2).
    if !use_braille {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled("● ", gray),
            Span::raw(locale.t(TextKey::LegendFullTurns)),
        ]));
    }
    lines
}

fn build_specs_lines(locale: Locale, theme: TuiTheme, specs: &CircuitSpecs) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Some(length_m) = specs.length_m {
        let km = f64::from(length_m) / 1_000.0;
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}: ", locale.t(TextKey::SpecLength)),
                theme.table_header(),
            ),
            Span::raw(format!("{km:.2} km ({length_m} m)")),
        ]));
    }
    if let Some(total) = specs.total_corners() {
        let detail = match (specs.left_corners, specs.right_corners) {
            (Some(left), Some(right)) => format!(
                "{total} ({left} {} / {right} {})",
                locale.t(TextKey::SpecLeftShort),
                locale.t(TextKey::SpecRightShort)
            ),
            _ => total.to_string(),
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}: ", locale.t(TextKey::SpecCorners)),
                theme.table_header(),
            ),
            Span::raw(detail),
        ]));
    }
    if let Some(straight_m) = specs.longest_straight_m {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}: ", locale.t(TextKey::SpecStraight)),
                theme.table_header(),
            ),
            Span::raw(format!("{straight_m} m")),
        ]));
    }
    if let Some(width_m) = specs.width_m {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}: ", locale.t(TextKey::SpecWidth)),
                theme.table_header(),
            ),
            Span::raw(format!("{width_m} m")),
        ]));
    }
    lines
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
