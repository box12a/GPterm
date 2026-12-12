//! Official Teams Roster view (`Tab::Teams`) with official MotoGP hex color swatches,
//! ellipsis truncation, rider rosters, and team banner side panel.

use gpterm_core::{StandingsKind, TextKey};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Row, Table};

use crate::app::TuiApp;
use crate::images::PhotoCrop;
use crate::input::NavTarget;
use crate::views::{
    TABLE_COL_SPACING, format_history_lines, push_card_accent_bar, push_detail_link_line,
    push_open_hd_photo_hint, render_photo_box, render_scrollable_details_with_links,
    render_table_scrollbar, resolve_table_col_widths, split_main_and_side, style_row_hover,
    truncate_with_ellipsis,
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

    let selected = app.teams_table.selected();
    let hovered = app.hovered_table_row();
    let rows: Vec<Row<'_>> = app
        .teams
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let swatch = t.color.map_or_else(
                || Span::raw("   -   "),
                |c| {
                    Span::styled(
                        format!(" {} ", c.background.to_hex()),
                        theme.official_badge(Some(c)),
                    )
                },
            );
            let row = Row::new([
                Cell::from(Line::from(swatch)),
                Cell::from(truncate_with_ellipsis(&t.name, team_w)),
                Cell::from(truncate_with_ellipsis(
                    t.constructor_name.as_deref().unwrap_or("-"),
                    ctor_w,
                )),
                Cell::from(truncate_with_ellipsis(&t.rider_names.join(", "), riders_w)),
            ]);
            style_row_hover(row, i, selected, hovered, theme, false)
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
    let offset = app.teams_table.offset();
    app.hit_map
        .set_simple_table(main_area, offset, total_rows, false);
    render_table_scrollbar(frame, main_area, total_rows, offset, app);

    if let Some(side) = side_area {
        render_side_panel(frame, side, app);
    }
}

fn render_side_panel(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;
    let show_photo_panel = app.show_images;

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

    let (img_url, caption, lines, nav_links) =
        build_team_side_content(app, inner.width, show_photo_panel);

    if show_photo_panel {
        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(inner);

        render_photo_box(
            frame,
            sections[0],
            app,
            img_url.as_deref(),
            &caption,
            PhotoCrop::Full,
            true,
        );
        render_scrollable_details_with_links(frame, area, sections[1], app, lines, &nav_links);
    } else {
        render_scrollable_details_with_links(frame, area, inner, app, lines, &nav_links);
    }
}

fn build_team_side_content(
    app: &TuiApp,
    inner_width: u16,
    show_photo_panel: bool,
) -> (
    Option<String>,
    String,
    Vec<Line<'static>>,
    Vec<crate::views::DetailLineLink>,
) {
    let locale = app.locale;
    let theme = app.theme;
    let idx = app.teams_table.selected().unwrap_or(0);
    let Some(team) = app.teams.get(idx) else {
        return (
            None,
            locale.t(TextKey::TitleTeams).to_owned(),
            vec![Line::from(locale.t(TextKey::MsgNoData))],
            Vec::new(),
        );
    };

    let mut details = Vec::new();
    let mut nav_links = Vec::new();
    if !show_photo_panel {
        push_card_accent_bar(&mut details, inner_width, team.color, theme);
    }
    details.push(Line::from(vec![
        Span::raw("  "),
        Span::styled("██ ", theme.official_accent(team.color)),
        Span::styled(team.name.clone(), theme.brand_title()),
    ]));
    details.push(Line::default());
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
    if let Some(color) = team.color {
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
    if !team.rider_names.is_empty() {
        details.push(Line::default());
        details.push(Line::from(Span::styled(
            format!("  {}", locale.t(TextKey::ColRiders)),
            theme.table_header(),
        )));
        for name in &team.rider_names {
            push_detail_link_line(
                &mut details,
                &mut nav_links,
                vec![Span::raw("   • ")],
                name.clone(),
                NavTarget::Rider {
                    name: name.clone(),
                    season: app.active_season_year(),
                    category: Some(app.selected_category.clone()),
                },
                app,
            );
        }
    }
    format_history_lines(
        app.highlighted_team_history(),
        app.is_loading_highlighted_team_history(),
        TextKey::MsgTeamNoHistory,
        StandingsKind::Teams,
        &team.name,
        app,
        &mut details,
        &mut nav_links,
    );
    if !show_photo_panel && team.picture_url.is_some() {
        push_open_hd_photo_hint(&mut details, locale, theme);
    }
    (
        team.picture_url.clone(),
        team.name.clone(),
        details,
        nav_links,
    )
}
