//! Official Riders Roster view (`Tab::Riders`) with team color badges, width-safe ISO tags,
//! ellipsis truncation, and adaptive portrait/profile side panel.

use gpterm_core::{StandingsKind, TextKey};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Row, Table};

use crate::app::TuiApp;
use crate::images::PhotoCrop;
use crate::input::NavTarget;
use crate::views::{
    TABLE_COL_SPACING, format_country_prefix, format_history_lines, push_card_accent_bar,
    push_detail_link_line, push_open_hd_photo_hint, render_photo_box,
    render_scrollable_details_with_links, render_table_scrollbar, resolve_table_col_widths,
    split_main_and_side, style_row_hover, truncate_with_ellipsis,
};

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

    let widths = [
        Constraint::Length(5),
        Constraint::Min(24),
        Constraint::Length(5),
        Constraint::Min(22),
        Constraint::Length(12),
    ];
    let col_widths = resolve_table_col_widths(main_area, &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColNum)),
        Cell::from(locale.t(TextKey::ColRider)),
        Cell::from(locale.t(TextKey::ColNation)),
        Cell::from(locale.t(TextKey::ColTeam)),
        Cell::from(locale.t(TextKey::ColConstructor)),
    ])
    .style(theme.table_header());

    let rider_w = col_widths.get(1).copied().unwrap_or(24).saturating_sub(1);
    let team_w = col_widths.get(3).copied().unwrap_or(22);
    let ctor_w = col_widths.get(4).copied().unwrap_or(12);

    let selected = app.riders_table.selected();
    let hovered = app.hovered_table_row();
    let rows: Vec<Row<'_>> = app
        .riders
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let num = r
                .number
                .map_or_else(|| " -- ".to_owned(), |n| format!(" {n:>2} "));
            let tag = format_country_prefix(
                app.emoji_flags,
                r.flag_emoji.as_deref(),
                r.country_iso.as_deref(),
            );
            let rider_text = truncate_with_ellipsis(&format!("{tag}{}", r.full_name), rider_w);
            let row = Row::new([
                Cell::from(Line::from(Span::styled(num, theme.official_badge(r.color)))),
                Cell::from(Line::from(vec![
                    Span::styled("▎", theme.official_accent(r.color)),
                    Span::raw(rider_text),
                ])),
                Cell::from(r.country_iso.as_deref().unwrap_or("-")),
                Cell::from(truncate_with_ellipsis(
                    r.team_name.as_deref().unwrap_or("-"),
                    team_w,
                )),
                Cell::from(truncate_with_ellipsis(
                    r.constructor_name.as_deref().unwrap_or("-"),
                    ctor_w,
                )),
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
    frame.render_stateful_widget(table, main_area, &mut app.riders_table);
    let offset = app.riders_table.offset();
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
        build_rider_side_content(app, inner.width, show_photo_panel);

    if show_photo_panel {
        let sections = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
            .split(inner);

        render_photo_box(
            frame,
            sections[0],
            app,
            img_url.as_deref(),
            &caption,
            PhotoCrop::HeadAndShoulders,
            true,
        );
        render_scrollable_details_with_links(frame, area, sections[1], app, lines, &nav_links);
    } else {
        render_scrollable_details_with_links(frame, area, inner, app, lines, &nav_links);
    }
}

fn build_rider_side_content(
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
    let idx = app.riders_table.selected().unwrap_or(0);
    let Some(rider) = app.riders.get(idx) else {
        return (
            None,
            locale.t(TextKey::TitleRiders).to_owned(),
            vec![Line::from(locale.t(TextKey::MsgNoData))],
            Vec::new(),
        );
    };

    let badge = Span::styled(
        format!(" #{} ", rider.number.unwrap_or(0)),
        theme.official_badge(rider.color),
    );
    let tag = format_country_prefix(
        app.emoji_flags,
        rider.flag_emoji.as_deref(),
        rider.country_iso.as_deref(),
    );
    let mut details = Vec::new();
    let mut nav_links = Vec::new();
    if !show_photo_panel {
        push_card_accent_bar(&mut details, inner_width, rider.color, theme);
    }
    details.push(Line::from(vec![
        Span::raw("  "),
        badge,
        Span::raw(format!(" {tag}{}", rider.full_name)),
    ]));
    details.push(Line::default());
    if let Some(cat) = &rider.category_name {
        details.push(Line::from(format!("  {cat}")));
    }
    if let Some(team) = &rider.team_name {
        push_detail_link_line(
            &mut details,
            &mut nav_links,
            vec![Span::raw(format!("  {}: ", locale.t(TextKey::ColTeam)))],
            team.clone(),
            NavTarget::Team {
                name: team.clone(),
                season: app.active_season_year(),
                category: Some(app.selected_category.clone()),
            },
            app,
        );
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
    format_history_lines(
        app.highlighted_rider_history(),
        app.is_loading_highlighted_rider_history(),
        TextKey::MsgRookieNoHistory,
        StandingsKind::Riders,
        &rider.full_name,
        app,
        &mut details,
        &mut nav_links,
    );
    let photo_url = rider
        .portrait_url
        .clone()
        .or_else(|| rider.flag_url.clone());
    if !show_photo_panel && photo_url.is_some() {
        push_open_hd_photo_hint(&mut details, locale, theme);
    }
    (photo_url, rider.full_name.clone(), details, nav_links)
}
