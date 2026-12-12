//! Championship Standings view (`Tab::Standings`) with sub-tabs:
//! Riders | BMW M Award | Teams | Constructors.

use gpterm_core::{StandingsKind, TextKey};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, Tabs, Wrap};

use crate::app::{StandingsData, TuiApp};
use crate::input::{HitAction, NavTarget};
use crate::views::{
    DetailLineLink, TABLE_COL_SPACING, format_country_prefix, push_detail_link_line,
    render_scrollable_details_with_links, render_table_scrollbar, resolve_table_col_widths,
    split_main_and_side, style_row_hover, truncate_with_ellipsis,
};

const SUB_TABS: [(StandingsKind, TextKey); 4] = [
    (StandingsKind::Riders, TextKey::SubTabRiders),
    (StandingsKind::BmwAward, TextKey::SubTabBmwAward),
    (StandingsKind::Teams, TextKey::SubTabTeams),
    (StandingsKind::Constructors, TextKey::SubTabConstructors),
];

/// Renders the Standings tab and its sub-tab strip.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(6)])
        .split(area);

    render_sub_tabs(frame, vertical[0], app);

    let (main_area, side_area) = split_main_and_side(vertical[1]);
    render_standings_table(frame, main_area, app);

    if let Some(side) = side_area {
        render_side_panel(frame, side, app);
    }
}

fn render_sub_tabs(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    // Style only the exact label Span (with plain un-underlined spaces around it and empty Tabs
    // padding) so the underline stops strictly at the text boundaries, and record exact hit rects.
    let sub_y = area.y + 1;
    let max_x = area.x.saturating_add(area.width.saturating_sub(1));
    let mut cur_x = area.x.saturating_add(1);
    let titles: Vec<Line<'_>> = SUB_TABS
        .iter()
        .map(|(kind, key)| {
            let label = locale.t(*key);
            let w = u16::try_from(Span::raw(label).width())
                .unwrap_or(0)
                .saturating_add(2);
            if cur_x < max_x && w > 0 {
                app.hit_map.push_click(
                    Rect::new(cur_x, sub_y, w.min(max_x - cur_x), 1),
                    HitAction::SelectSubTab(*kind),
                );
            }
            cur_x = cur_x.saturating_add(w).saturating_add(1);
            let style = if *kind == app.standings_kind {
                theme.active_sub_tab()
            } else if app.hovered_action == Some(HitAction::SelectSubTab(*kind)) {
                theme.hover_item()
            } else {
                theme.inactive_tab()
            };
            Line::from(vec![
                Span::raw(" "),
                Span::styled(label, style),
                Span::raw(" "),
            ])
        })
        .collect();
    let selected = SUB_TABS
        .iter()
        .position(|(k, _)| *k == app.standings_kind)
        .unwrap_or(0);

    let tabs = Tabs::new(titles)
        .select(selected)
        .padding("", "")
        .style(theme.base())
        .highlight_style(Style::default())
        .divider(Span::styled("│", theme.muted()))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base()),
        );
    frame.render_widget(tabs, area);
}

fn render_standings_table(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let Some(data) = app.standings.clone() else {
        let msg = if app.is_loading {
            locale.t(TextKey::StatusLoading)
        } else {
            locale.t(TextKey::MsgNoData)
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border())
            .style(theme.base());
        frame.render_widget(Paragraph::new(format!(" {msg}")).block(block), area);
        return;
    };

    match data {
        StandingsData::Riders(standings) if standings.rows.is_empty() => {
            render_empty_standings(
                frame,
                area,
                app,
                format!(
                    " {} — {} ({}) ",
                    locale.t(TextKey::TitleRidersStandings),
                    standings.category_name,
                    standings.season_year
                ),
                standings.api_blocked,
            );
        }
        StandingsData::BmwAward(standings) if standings.rows.is_empty() => {
            render_empty_standings(
                frame,
                area,
                app,
                format!(
                    " {} ({}) ",
                    locale.t(TextKey::TitleBmwAward),
                    standings.season_year
                ),
                standings.api_blocked,
            );
        }
        StandingsData::Teams(group) if group.rows.is_empty() => {
            render_empty_standings(
                frame,
                area,
                app,
                format!(
                    " {} — {} ({}) ",
                    locale.t(TextKey::TitleTeamsStandings),
                    group.category_name,
                    group.season_year
                ),
                group.api_blocked,
            );
        }
        StandingsData::Constructors(group) if group.rows.is_empty() => {
            render_empty_standings(
                frame,
                area,
                app,
                format!(
                    " {} — {} ({}) ",
                    locale.t(TextKey::TitleConstructorsStandings),
                    group.category_name,
                    group.season_year
                ),
                group.api_blocked,
            );
        }
        StandingsData::Riders(standings) => render_riders_table(frame, area, app, &standings),
        StandingsData::BmwAward(standings) => render_bmw_table(frame, area, app, &standings),
        StandingsData::Teams(group) | StandingsData::Constructors(group) => {
            render_group_table(frame, area, app, &group);
        }
    }
}

fn render_empty_standings(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &TuiApp,
    title: String,
    api_blocked: bool,
) {
    let locale = app.locale;
    let theme = app.theme;
    let (msg, style) = if api_blocked {
        (
            locale.t(TextKey::MsgStandingsApiBlocked),
            theme.warning_badge(),
        )
    } else {
        (locale.t(TextKey::MsgNoStandingsForSeason), theme.muted())
    };
    let empty = Paragraph::new(vec![
        Line::default(),
        Line::from(Span::styled(format!("  {msg}"), style)),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border())
            .style(theme.base())
            .title(Span::styled(title, theme.brand_title())),
    )
    .style(theme.base())
    .wrap(Wrap { trim: true });
    frame.render_widget(empty, area);
}

fn render_riders_table(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    standings: &gpterm_core::domain::RiderStandings,
) {
    let locale = app.locale;
    let theme = app.theme;
    let title = format!(
        " {} — {} ({}) ",
        locale.t(TextKey::TitleRidersStandings),
        standings.category_name,
        standings.season_year
    );
    let widths = [
        Constraint::Length(4),
        Constraint::Length(5),
        Constraint::Min(22),
        Constraint::Min(20),
        Constraint::Length(6),
        Constraint::Length(5),
        Constraint::Length(6),
        Constraint::Length(5),
    ];
    let col_widths = resolve_table_col_widths(area, &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColPos)),
        Cell::from(locale.t(TextKey::ColNum)),
        Cell::from(locale.t(TextKey::ColRider)),
        Cell::from(locale.t(TextKey::ColTeam)),
        Cell::from(locale.t(TextKey::ColPoints)),
        Cell::from(locale.t(TextKey::ColWins)),
        Cell::from(locale.t(TextKey::ColSprintWins)),
        Cell::from(locale.t(TextKey::ColPodiums)),
    ])
    .style(theme.table_header());

    let rider_w = col_widths.get(2).copied().unwrap_or(22).saturating_sub(1);
    let team_w = col_widths.get(3).copied().unwrap_or(20);

    let selected = app.standings_table.selected();
    let hovered = app.hovered_table_row();
    let rows: Vec<Row<'_>> = standings
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let num = r
                .rider_number
                .map_or_else(|| " -- ".to_owned(), |n| format!(" {n:>2} "));
            let tag = format_country_prefix(
                app.emoji_flags,
                r.flag_emoji.as_deref(),
                r.country_iso.as_deref(),
            );
            let rider_text = truncate_with_ellipsis(&format!("{tag}{}", r.rider_name), rider_w);
            let team_text = truncate_with_ellipsis(r.team_name.as_deref().unwrap_or("-"), team_w);
            let row = Row::new([
                Cell::from(format!("{:>2}", r.position)),
                Cell::from(Line::from(Span::styled(num, theme.official_badge(r.color)))),
                Cell::from(Line::from(vec![
                    Span::styled("▎", theme.official_accent(r.color)),
                    Span::raw(rider_text),
                ])),
                Cell::from(team_text),
                Cell::from(format_points(r.points)),
                Cell::from(r.race_wins.to_string()),
                Cell::from(r.sprint_wins.to_string()),
                Cell::from(r.podiums.to_string()),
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
    frame.render_stateful_widget(table, area, &mut app.standings_table);
    let offset = app.standings_table.offset();
    app.hit_map
        .set_simple_table(area, offset, total_rows, false);
    render_table_scrollbar(frame, area, total_rows, offset, app);
}

fn render_bmw_table(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    standings: &gpterm_core::domain::BmwAwardStandings,
) {
    let locale = app.locale;
    let theme = app.theme;
    let title = format!(
        " {} ({}) ",
        locale.t(TextKey::TitleBmwAward),
        standings.season_year
    );
    let widths = [
        Constraint::Length(4),
        Constraint::Length(5),
        Constraint::Min(22),
        Constraint::Min(20),
        Constraint::Length(12),
        Constraint::Length(6),
    ];
    let col_widths = resolve_table_col_widths(area, &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColPos)),
        Cell::from(locale.t(TextKey::ColNum)),
        Cell::from(locale.t(TextKey::ColRider)),
        Cell::from(locale.t(TextKey::ColTeam)),
        Cell::from(locale.t(TextKey::ColConstructor)),
        Cell::from(locale.t(TextKey::ColPoints)),
    ])
    .style(theme.table_header());

    let rider_w = col_widths.get(2).copied().unwrap_or(22).saturating_sub(1);
    let team_w = col_widths.get(3).copied().unwrap_or(20);
    let ctor_w = col_widths.get(4).copied().unwrap_or(12);

    let selected = app.standings_table.selected();
    let hovered = app.hovered_table_row();
    let rows: Vec<Row<'_>> = standings
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let num = r
                .rider_number
                .map_or_else(|| " -- ".to_owned(), |n| format!(" {n:>2} "));
            let tag = format_country_prefix(
                app.emoji_flags,
                r.flag_emoji.as_deref(),
                r.country_iso.as_deref(),
            );
            let rider_text = truncate_with_ellipsis(&format!("{tag}{}", r.rider_name), rider_w);
            let row = Row::new([
                Cell::from(format!("{:>2}", r.position)),
                Cell::from(Line::from(Span::styled(num, theme.official_badge(r.color)))),
                Cell::from(Line::from(vec![
                    Span::styled("▎", theme.official_accent(r.color)),
                    Span::raw(rider_text),
                ])),
                Cell::from(truncate_with_ellipsis(
                    r.team_name.as_deref().unwrap_or("-"),
                    team_w,
                )),
                Cell::from(truncate_with_ellipsis(
                    r.constructor_name.as_deref().unwrap_or("-"),
                    ctor_w,
                )),
                Cell::from(format_points(r.points)),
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
    frame.render_stateful_widget(table, area, &mut app.standings_table);
    let offset = app.standings_table.offset();
    app.hit_map
        .set_simple_table(area, offset, total_rows, false);
    render_table_scrollbar(frame, area, total_rows, offset, app);
}

fn render_group_table(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    group: &gpterm_core::domain::GroupStandings,
) {
    let locale = app.locale;
    let theme = app.theme;
    let title_key = if app.standings_kind == StandingsKind::Teams {
        TextKey::TitleTeamsStandings
    } else {
        TextKey::TitleConstructorsStandings
    };
    let title = format!(
        " {} — {} ({}) ",
        locale.t(title_key),
        group.category_name,
        group.season_year
    );
    let widths = [
        Constraint::Length(4),
        Constraint::Min(26),
        Constraint::Length(14),
        Constraint::Length(7),
        Constraint::Length(6),
        Constraint::Length(6),
    ];
    let col_widths = resolve_table_col_widths(area, &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColPos)),
        Cell::from(locale.t(TextKey::ColTeam)),
        Cell::from(locale.t(TextKey::ColConstructor)),
        Cell::from(locale.t(TextKey::ColPoints)),
        Cell::from(locale.t(TextKey::ColWins)),
        Cell::from(locale.t(TextKey::ColSprintWins)),
    ])
    .style(theme.table_header());

    let name_w = col_widths.get(1).copied().unwrap_or(26).saturating_sub(3);
    let sub_w = col_widths.get(2).copied().unwrap_or(14);

    let selected = app.standings_table.selected();
    let hovered = app.hovered_table_row();
    let rows: Vec<Row<'_>> = group
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let row = Row::new([
                Cell::from(format!("{:>2}", r.position)),
                Cell::from(Line::from(vec![
                    Span::styled("██ ", theme.official_accent(r.color)),
                    Span::raw(truncate_with_ellipsis(&r.name, name_w)),
                ])),
                Cell::from(truncate_with_ellipsis(
                    r.subtitle.as_deref().unwrap_or("-"),
                    sub_w,
                )),
                Cell::from(format_points(r.points)),
                Cell::from(r.race_wins.to_string()),
                Cell::from(r.sprint_wins.to_string()),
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
    frame.render_stateful_widget(table, area, &mut app.standings_table);
    let offset = app.standings_table.offset();
    app.hit_map
        .set_simple_table(area, offset, total_rows, false);
    render_table_scrollbar(frame, area, total_rows, offset, app);
}

fn render_side_panel(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;
    let (lines, nav_links) = build_standings_side_lines(app);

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
    render_scrollable_details_with_links(frame, area, inner, app, lines, &nav_links);
}

fn build_standings_side_lines(app: &TuiApp) -> (Vec<Line<'static>>, Vec<DetailLineLink>) {
    let locale = app.locale;
    let idx = app.standings_table.selected().unwrap_or(0);
    let mut lines = Vec::new();
    let mut nav_links = Vec::new();

    match &app.standings {
        Some(StandingsData::Riders(s)) => {
            if let Some(r) = s.rows.get(idx) {
                append_rider_standing_side_lines(&mut lines, &mut nav_links, app, s.season_year, r);
            }
        }
        Some(StandingsData::BmwAward(s)) => {
            if let Some(r) = s.rows.get(idx) {
                append_bmw_side_lines(&mut lines, &mut nav_links, app, s.season_year, r);
            }
        }
        Some(StandingsData::Teams(g)) => {
            append_group_side_lines(&mut lines, &mut nav_links, app, g, idx, true);
        }
        Some(StandingsData::Constructors(g)) => {
            append_group_side_lines(&mut lines, &mut nav_links, app, g, idx, false);
        }
        None => lines.push(Line::from(locale.t(TextKey::MsgNoData))),
    }
    (lines, nav_links)
}

fn append_rider_standing_side_lines(
    lines: &mut Vec<Line<'static>>,
    nav_links: &mut Vec<DetailLineLink>,
    app: &TuiApp,
    season_year: gpterm_api::SeasonYear,
    r: &gpterm_core::domain::RiderStandingRow,
) {
    let locale = app.locale;
    let theme = app.theme;
    let badge = Span::styled(
        format!(" #{} ", r.rider_number.unwrap_or(0)),
        theme.official_badge(r.color),
    );
    let tag = format_country_prefix(
        app.emoji_flags,
        r.flag_emoji.as_deref(),
        r.country_iso.as_deref(),
    );
    push_detail_link_line(
        lines,
        nav_links,
        vec![badge, Span::raw(format!(" {tag}"))],
        r.rider_name.clone(),
        NavTarget::Rider {
            name: r.rider_name.clone(),
            season: Some(season_year),
            category: Some(app.selected_category.clone()),
        },
        app,
    );
    lines.push(Line::default());
    if let Some(team) = &r.team_name {
        push_detail_link_line(
            lines,
            nav_links,
            vec![Span::raw(format!("  {}: ", locale.t(TextKey::ColTeam)))],
            team.clone(),
            NavTarget::Team {
                name: team.clone(),
                season: Some(season_year),
                category: Some(app.selected_category.clone()),
            },
            app,
        );
    }
    if let Some(bike) = &r.constructor_name {
        lines.push(Line::from(format!(
            "  {}: {bike}",
            locale.t(TextKey::ColConstructor)
        )));
    }
    lines.push(Line::from(format!(
        "  {}: {}",
        locale.t(TextKey::ColPoints),
        format_points(r.points)
    )));
    lines.push(Line::from(format!(
        "  {}: {}  |  {}: {}  |  {}: {}",
        locale.t(TextKey::ColWins),
        r.race_wins,
        locale.t(TextKey::ColSprintWins),
        r.sprint_wins,
        locale.t(TextKey::ColPodiums),
        r.podiums
    )));
}

fn append_bmw_side_lines(
    lines: &mut Vec<Line<'static>>,
    nav_links: &mut Vec<DetailLineLink>,
    app: &TuiApp,
    season_year: gpterm_api::SeasonYear,
    r: &gpterm_core::domain::BmwAwardRow,
) {
    let locale = app.locale;
    let theme = app.theme;
    let badge = Span::styled(
        format!(" #{} ", r.rider_number.unwrap_or(0)),
        theme.official_badge(r.color),
    );
    let tag = format_country_prefix(
        app.emoji_flags,
        r.flag_emoji.as_deref(),
        r.country_iso.as_deref(),
    );
    push_detail_link_line(
        lines,
        nav_links,
        vec![badge, Span::raw(format!(" {tag}"))],
        r.rider_name.clone(),
        NavTarget::Rider {
            name: r.rider_name.clone(),
            season: Some(season_year),
            category: Some("motogp".to_owned()),
        },
        app,
    );
    lines.push(Line::default());
    if let Some(team) = &r.team_name {
        push_detail_link_line(
            lines,
            nav_links,
            vec![Span::raw("  ")],
            team.clone(),
            NavTarget::Team {
                name: team.clone(),
                season: Some(season_year),
                category: Some("motogp".to_owned()),
            },
            app,
        );
    }
    lines.push(Line::from(format!(
        "  {}: {}",
        locale.t(TextKey::ColPoints),
        format_points(r.points)
    )));
}

fn append_group_side_lines(
    lines: &mut Vec<Line<'static>>,
    nav_links: &mut Vec<DetailLineLink>,
    app: &TuiApp,
    g: &gpterm_core::domain::GroupStandings,
    idx: usize,
    link_to_team: bool,
) {
    let locale = app.locale;
    let theme = app.theme;
    if let Some(r) = g.rows.get(idx) {
        if link_to_team {
            push_detail_link_line(
                lines,
                nav_links,
                vec![Span::styled("██ ", theme.official_accent(r.color))],
                r.name.clone(),
                NavTarget::Team {
                    name: r.name.clone(),
                    season: Some(g.season_year),
                    category: Some(app.selected_category.clone()),
                },
                app,
            );
        } else {
            lines.push(Line::from(vec![
                Span::styled("██ ", theme.official_accent(r.color)),
                Span::styled(r.name.clone(), theme.brand_title()),
            ]));
        }
        if let Some(sub) = &r.subtitle {
            lines.push(Line::from(format!("  {sub}")));
        }
        lines.push(Line::from(format!(
            "  {}: {}",
            locale.t(TextKey::ColPoints),
            format_points(r.points)
        )));
    }
    if g.is_derived {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            locale.t(TextKey::NoteDerivedStandings),
            theme.muted(),
        )));
    }
}

fn format_points(points: f64) -> String {
    if (points - points.round()).abs() < f64::EPSILON {
        format!("{points:.0}")
    } else {
        format!("{points:.1}")
    }
}
