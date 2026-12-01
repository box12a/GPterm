//! Official Riders Roster view (`Tab::Riders`) with team color badges, flags,
//! and adaptive portrait/profile side panel.

use gpterm_core::TextKey;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap};

use crate::app::TuiApp;
use crate::views::{render_image_box, split_main_and_side};

/// Renders the Official Riders Roster tab.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let (main_area, side_area) = split_main_and_side(area);
    let locale = app.locale;
    let theme = app.theme;

    let season_str = app
        .resolved_season_year
        .or(app.selected_season)
        .map_or_else(|| "—".to_owned(), |y| y.to_string());
    let title = format!(" {} ({season_str}) ", locale.t(TextKey::TitleRiders));

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColNum)),
        Cell::from(locale.t(TextKey::ColRider)),
        Cell::from(locale.t(TextKey::ColNation)),
        Cell::from(locale.t(TextKey::ColTeam)),
        Cell::from(locale.t(TextKey::ColConstructor)),
    ])
    .style(theme.table_header());

    let rows: Vec<Row<'_>> = app
        .riders
        .iter()
        .map(|r| {
            let num = r
                .number
                .map_or_else(|| " -- ".to_owned(), |n| format!(" {n:>2} "));
            let flag = r
                .flag_emoji
                .as_deref()
                .map_or_else(String::new, |f| format!("{f} "));
            Row::new([
                Cell::from(Line::from(Span::styled(num, theme.official_badge(r.color)))),
                Cell::from(Line::from(vec![
                    Span::styled("▎", theme.official_accent(r.color)),
                    Span::raw(format!("{flag}{}", r.full_name)),
                ])),
                Cell::from(r.country_iso.as_deref().unwrap_or("-")),
                Cell::from(r.team_name.as_deref().unwrap_or("-")),
                Cell::from(r.constructor_name.as_deref().unwrap_or("-")),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(5),
        Constraint::Min(24),
        Constraint::Length(5),
        Constraint::Min(22),
        Constraint::Length(12),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .row_highlight_style(theme.selected_row())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base())
                .title(Span::styled(title, theme.brand_title())),
        )
        .style(theme.base());
    frame.render_stateful_widget(table, main_area, &mut app.riders_table);

    if let Some(side) = side_area {
        render_side_panel(frame, side, app);
    }
}

fn render_side_panel(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.border())
        .style(theme.base())
        .title(Span::styled(
            format!(" {} ", locale.t(TextKey::PanelDetails)),
            theme.table_header(),
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(inner);

    let idx = app.riders_table.selected().unwrap_or(0);
    let (img_url, caption, lines) = if let Some(rider) = app.riders.get(idx) {
        let badge = Span::styled(
            format!(" #{} ", rider.number.unwrap_or(0)),
            theme.official_badge(rider.color),
        );
        let flag = rider
            .flag_emoji
            .as_deref()
            .map_or_else(String::new, |f| format!("{f} "));
        let mut details = vec![
            Line::from(vec![
                badge,
                Span::raw(format!(" {flag}{}", rider.full_name)),
            ]),
            Line::default(),
        ];
        if let Some(cat) = &rider.category_name {
            details.push(Line::from(format!("  {cat}")));
        }
        if let Some(team) = &rider.team_name {
            details.push(Line::from(format!(
                "  {}: {team}",
                locale.t(TextKey::ColTeam)
            )));
        }
        if let Some(ctor) = &rider.constructor_name {
            details.push(Line::from(format!(
                "  {}: {ctor}",
                locale.t(TextKey::ColConstructor)
            )));
        }
        if let Some(color) = rider.color {
            details.push(Line::from(vec![
                Span::styled(
                    format!("  {}: ", locale.t(TextKey::ColColor)),
                    theme.muted(),
                ),
                Span::styled(
                    format!(" {} ", color.background.to_hex()),
                    theme.official_badge(Some(color)),
                ),
            ]));
        }
        (
            rider
                .portrait_url
                .clone()
                .or_else(|| rider.flag_url.clone()),
            rider.full_name.clone(),
            details,
        )
    } else {
        (
            None,
            locale.t(TextKey::TitleRiders).to_owned(),
            vec![Line::from(locale.t(TextKey::MsgNoData))],
        )
    };

    render_image_box(frame, sections[0], app, img_url.as_deref(), &caption);

    let info = Paragraph::new(lines)
        .style(theme.base())
        .wrap(Wrap { trim: true });
    frame.render_widget(info, sections[1]);
}
