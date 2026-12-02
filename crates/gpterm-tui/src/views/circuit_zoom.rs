//! Centered fullscreen circuit map zoom popup (`z`) with high-resolution rendering
//! (native Kitty/Sixel/iTerm2 HD pixels or 2×4 colored Unicode Braille) and complete legend.

use gpterm_core::{RgbColor, TextKey};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::app::TuiApp;
use crate::views::render_circuit_image_box;

/// Renders the centered zoomed circuit popup over the active view.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let popup = centered_rect(86, 86, area);
    frame.render_widget(Clear, popup);

    let locale = app.locale;
    let theme = app.theme;

    let (circuit_url, circuit_name) = app.active_circuit_context();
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

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(4)])
        .split(inner);

    render_circuit_image_box(
        frame,
        sections[0],
        app,
        circuit_url.as_deref(),
        &circuit_name,
    );

    let red = Style::new().fg(theme.rgb(RgbColor::new(235, 38, 32)));
    let white = Style::new().fg(theme.rgb(RgbColor::new(245, 245, 245)));
    let gray = theme.muted();

    let legend_lines = vec![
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
        Line::from(vec![
            Span::raw("  "),
            Span::styled("● ", gray),
            Span::raw(locale.t(TextKey::LegendFullTurns)),
        ]),
    ];

    let legend = Paragraph::new(legend_lines)
        .style(theme.base())
        .wrap(Wrap { trim: true });
    frame.render_widget(legend, sections[1]);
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
