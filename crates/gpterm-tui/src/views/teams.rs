//! Official Teams Roster view (`Tab::Teams`) with official MotoGP hex color swatches,
//! ellipsis truncation, rider rosters, and team banner side panel.

use gpterm_core::TextKey;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Row, Table};

use crate::app::TuiApp;
use crate::images::PhotoCrop;
use crate::views::{
    TABLE_COL_SPACING, render_photo_box, render_scrollable_details, render_table_scrollbar,
    resolve_table_col_widths, split_main_and_side, truncate_with_ellipsis,
};

/// Renders the Official Teams Roster tab.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let (main_area, side_area) = split_main_and_side(area);
    let locale = app.locale;
    let theme = app.theme;

    let season_str = app
        .resolved_season_year
        .or(app.selected_season)
        .map_or_else(|| "—".to_owned(), |y| y.to_string());
    let title = format!(" {} ({season_str}) ", locale.t(TextKey::TitleTeams));

    let widths = [
        Constraint::Length(10),
        Constraint::Min(24),
        Constraint::Length(12),
        Constraint::Min(24),
    ];
    let col_widths = resolve_table_col_widths(main_area, &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColColor)),
        Cell::from(locale.t(TextKey::ColTeam)),
        Cell::from(locale.t(TextKey::ColConstructor)),
        Cell::from(locale.t(TextKey::ColRiders)),
    ])
    .style(theme.table_header());

    let team_w = col_widths.get(1).copied().unwrap_or(24);
    let ctor_w = col_widths.get(2).copied().unwrap_or(12);
    let riders_w = col_widths.get(3).copied().unwrap_or(24);

    let rows: Vec<Row<'_>> = app
        .teams
        .iter()
        .map(|t| {
            let swatch = t.color.map_or_else(
                || Span::raw("   -   "),
                |c| {
                    Span::styled(
                        format!(" {} ", c.background.to_hex()),
                        theme.official_badge(Some(c)),
                    )
                },
            );
            Row::new([
                Cell::from(Line::from(swatch)),
                Cell::from(truncate_with_ellipsis(&t.name, team_w)),
                Cell::from(truncate_with_ellipsis(
                    t.constructor_name.as_deref().unwrap_or("-"),
                    ctor_w,
                )),
                Cell::from(truncate_with_ellipsis(&t.rider_names.join(", "), riders_w)),
            ])
        })
        .collect();

    let total_rows = rows.len();
    let table = Table::new(rows, widths)
        .header(header)
        .column_spacing(TABLE_COL_SPACING)
        .row_highlight_style(theme.selected_row())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base())
                .title(Span::styled(title, theme.brand_title())),
        )
        .style(theme.base());
    frame.render_stateful_widget(table, main_area, &mut app.teams_table);
    render_table_scrollbar(frame, main_area, total_rows, app.teams_table.offset(), app);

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
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner);

    let idx = app.teams_table.selected().unwrap_or(0);
    let (img_url, caption, lines) = if let Some(team) = app.teams.get(idx) {
        let mut details = vec![
            Line::from(vec![
                Span::styled("██ ", theme.official_accent(team.color)),
                Span::styled(team.name.clone(), theme.brand_title()),
            ]),
            Line::default(),
        ];
        if let Some(ctor) = &team.constructor_name {
            details.push(Line::from(format!(
                "  {}: {ctor}",
                locale.t(TextKey::ColConstructor)
            )));
        }
        if let Some(kind) = &team.team_type {
            details.push(Line::from(format!(
                "  {}: {kind}",
                locale.t(TextKey::ColKind)
            )));
        }
        if !team.rider_names.is_empty() {
            details.push(Line::default());
            details.push(Line::from(Span::styled(
                format!("  {}", locale.t(TextKey::ColRiders)),
                theme.table_header(),
            )));
            for name in &team.rider_names {
                details.push(Line::from(format!("   • {name}")));
            }
        }
        (team.picture_url.clone(), team.name.clone(), details)
    } else {
        (
            None,
            locale.t(TextKey::TitleTeams).to_owned(),
            vec![Line::from(locale.t(TextKey::MsgNoData))],
        )
    };

    render_photo_box(
        frame,
        sections[0],
        app,
        img_url.as_deref(),
        &caption,
        PhotoCrop::Full,
        true,
    );
    render_scrollable_details(frame, area, sections[1], app, lines);
}
