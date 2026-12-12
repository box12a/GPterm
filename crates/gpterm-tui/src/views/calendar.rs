//! Calendar (`List`), Grand Prix Weekend (`Event`), and Session Classification (`Session`) views
//! with multi-era weekend format badges, qualifying cutoff separators, official circuit maps,
//! contextual Race/Sprint Starting Grid, and structured `TrackWeather` cards.

use gpterm_api::SessionKind;
use gpterm_core::domain::{
    ClassificationRow, EventDetail, SessionClassification, SessionSummary, SpeedKind,
};
use gpterm_core::{GridTarget, NonClassifiedGroup, TextKey, classify_rider_group};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Wrap};

use crate::app::{CalendarDrill, TuiApp};
use crate::input::NavTarget;
use crate::views::{
    GroupedRiderIndices, TABLE_COL_SPACING, compute_circuit_box_height, dual_time_detail_lines,
    format_country_prefix, format_weather_compact, invert_visual_row_map, push_detail_link_line,
    render_circuit_with_caption_and_legend, render_scrollable_details,
    render_scrollable_details_with_links, render_table_scrollbar, render_table_section_headers,
    resolve_table_col_widths, split_main_and_side, style_row_hover, truncate_with_ellipsis,
    weather_detail_lines,
};

/// Renders the Calendar tab according to its active [`CalendarDrill`] depth.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    match app.calendar_drill.clone() {
        CalendarDrill::List => render_calendar_list(frame, area, app),
        CalendarDrill::Event { .. } => render_event_detail(frame, area, app),
        CalendarDrill::Session { .. } => render_session_classification(frame, area, app),
    }
}

fn render_calendar_list(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let (main_area, side_area) = split_main_and_side(area);
    let locale = app.locale;
    let theme = app.theme;

    let season_str = app
        .resolved_season_year
        .or(app.selected_season)
        .map_or_else(|| "—".to_owned(), |y| y.to_string());
    let tests_hint = if app.include_tests {
        format!(" • {}", locale.t(TextKey::LabelTestsIncluded))
    } else {
        String::new()
    };
    let title = format!(
        " {} ({season_str}){tests_hint} ",
        locale.t(TextKey::TitleCalendar)
    );

    if app.calendar_events.is_empty() {
        render_empty_calendar_box(frame, main_area, app, title);
        if let Some(side) = side_area {
            render_calendar_side_panel(frame, side, app);
        }
        return;
    }

    let widths = [
        Constraint::Length(6),
        Constraint::Min(28),
        Constraint::Min(20),
        Constraint::Length(23),
        Constraint::Length(5),
        Constraint::Length(11),
    ];
    let col_widths = resolve_table_col_widths(main_area, &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColRound)),
        Cell::from(locale.t(TextKey::ColEvent)),
        Cell::from(locale.t(TextKey::ColCircuit)),
        Cell::from(locale.t(TextKey::ColDates)),
        Cell::from(locale.t(TextKey::ColKind)),
        Cell::from(locale.t(TextKey::ColStatus)),
    ])
    .style(theme.table_header());

    let selected = app.calendar_table.selected();
    let hovered = app.hovered_table_row();
    let rows: Vec<Row<'_>> = app
        .calendar_events
        .iter()
        .enumerate()
        .map(|(i, ev)| {
            style_row_hover(
                build_calendar_list_row(app, ev, &col_widths),
                i,
                selected,
                hovered,
                theme,
                false,
            )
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
    frame.render_stateful_widget(table, main_area, &mut app.calendar_table);
    let offset = app.calendar_table.offset();
    app.hit_map
        .set_simple_table(main_area, offset, total_rows, true);
    render_table_scrollbar(frame, main_area, total_rows, offset, app);

    if let Some(side) = side_area {
        render_calendar_side_panel(frame, side, app);
    }
}

fn build_calendar_list_row<'a>(
    app: &TuiApp,
    ev: &gpterm_core::domain::EventSummary,
    col_widths: &[u16],
) -> Row<'a> {
    let event_w = col_widths.get(1).copied().unwrap_or(28);
    let circuit_w = col_widths.get(2).copied().unwrap_or(20);
    let dates_w = col_widths.get(3).copied().unwrap_or(23);
    let status_w = col_widths.get(5).copied().unwrap_or(11);
    let tag = format_country_prefix(
        app.emoji_flags,
        ev.flag_emoji.as_deref(),
        ev.country_iso.as_deref(),
    );
    let dates = match (&ev.date_start, &ev.date_end) {
        (Some(s), Some(e)) => format!("{s} → {e}"),
        (Some(s), None) => s.clone(),
        _ => "-".to_owned(),
    };
    let kind = if ev.is_test {
        app.locale.t(TextKey::KindTest)
    } else {
        app.locale.t(TextKey::KindGrandPrix)
    };
    Row::new([
        Cell::from(truncate_with_ellipsis(&ev.short_name, 6)),
        Cell::from(truncate_with_ellipsis(
            &format!("{tag}{}", ev.name),
            event_w,
        )),
        Cell::from(truncate_with_ellipsis(&ev.circuit_name, circuit_w)),
        Cell::from(truncate_with_ellipsis(&dates, dates_w)),
        Cell::from(kind),
        Cell::from(truncate_with_ellipsis(
            ev.status.as_deref().unwrap_or("-"),
            status_w,
        )),
    ])
}

fn render_empty_calendar_box(frame: &mut Frame<'_>, area: Rect, app: &TuiApp, title: String) {
    let locale = app.locale;
    let theme = app.theme;
    let msg = if app.is_loading {
        locale.t(TextKey::StatusLoading)
    } else {
        locale.t(TextKey::MsgNoGrandPrixForSeason)
    };
    let empty = Paragraph::new(vec![
        Line::default(),
        Line::from(Span::styled(format!("  {msg}"), theme.muted())),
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

fn render_calendar_side_panel(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;
    let idx = app.calendar_table.selected().unwrap_or(0);
    let lines = if let Some(ev) = app.calendar_events.get(idx) {
        let tag = format_country_prefix(
            app.emoji_flags,
            ev.flag_emoji.as_deref(),
            ev.country_iso.as_deref(),
        );
        let mut detail_lines = vec![
            Line::from(Span::styled(
                format!("{tag}{}", ev.name),
                theme.brand_title(),
            )),
            Line::default(),
            Line::from(format!(
                "  {}: {}",
                locale.t(TextKey::ColRound),
                ev.short_name
            )),
            Line::from(format!(
                "  {}: {}",
                locale.t(TextKey::ColCircuit),
                ev.circuit_name
            )),
            Line::from(format!(
                "  {}: {}",
                locale.t(TextKey::ColNation),
                ev.country_name
            )),
            Line::from(format!(
                "  {}: {}",
                locale.t(TextKey::ColStatus),
                ev.status.as_deref().unwrap_or("-")
            )),
        ];
        if !ev.categories.is_empty() {
            detail_lines.push(Line::from(format!(
                "  {}: {}",
                locale.t(TextKey::LabelCategories),
                ev.categories.join(", ")
            )));
        }
        detail_lines.push(Line::default());
        detail_lines.push(Line::from(Span::styled(
            "  Enter → Sessions & Weather",
            theme.muted(),
        )));
        detail_lines
    } else {
        vec![Line::from(locale.t(TextKey::MsgNoData))]
    };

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
    render_scrollable_details(frame, area, inner, app, lines);
}

fn render_event_detail(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let Some(detail) = app.event_detail.clone() else {
        let msg = if app.is_loading {
            locale.t(TextKey::StatusLoading)
        } else {
            locale.t(TextKey::MsgNoData)
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border())
            .style(theme.base())
            .title(Span::styled(
                format!(" {} ", locale.t(TextKey::TitleEventDetail)),
                theme.brand_title(),
            ));
        frame.render_widget(Paragraph::new(format!(" {msg}")).block(block), area);
        return;
    };

    let (main_area, side_area) = split_main_and_side(area);
    render_event_sessions(frame, main_area, app, &detail);

    if let Some(side) = side_area {
        render_event_side_panel(frame, side, app, &detail);
    }
}

fn render_event_sessions(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    detail: &EventDetail,
) {
    let locale = app.locale;
    let theme = app.theme;

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(6)])
        .split(area);

    render_event_banner(frame, layout[0], app, detail);

    let widths = [
        Constraint::Length(8),
        Constraint::Length(11),
        Constraint::Min(28),
        Constraint::Min(18),
    ];
    let col_widths = resolve_table_col_widths(layout[1], &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColSession)),
        Cell::from(locale.t(TextKey::ColStatus)),
        Cell::from(locale.t(TextKey::ColConditions)),
        Cell::from("NOTES"),
    ])
    .style(theme.table_header());

    let selected = app.event_sessions_table.selected();
    let hovered = app.hovered_table_row();
    let rows: Vec<Row<'_>> = detail
        .sessions
        .iter()
        .enumerate()
        .map(|(i, s)| {
            style_row_hover(
                build_event_session_row(app, s, &col_widths),
                i,
                selected,
                hovered,
                theme,
                false,
            )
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
                .title(Span::styled(
                    format!(" {} ", locale.t(TextKey::TitleEventDetail)),
                    theme.brand_title(),
                )),
        )
        .style(theme.base());
    frame.render_stateful_widget(table, layout[1], &mut app.event_sessions_table);
    let offset = app.event_sessions_table.offset();
    app.hit_map
        .set_simple_table(layout[1], offset, total_rows, true);
    render_table_scrollbar(frame, layout[1], total_rows, offset, app);
}

fn render_event_banner(frame: &mut Frame<'_>, area: Rect, app: &TuiApp, detail: &EventDetail) {
    let locale = app.locale;
    let theme = app.theme;
    let tag = format_country_prefix(
        app.emoji_flags,
        detail.event.flag_emoji.as_deref(),
        detail.event.country_iso.as_deref(),
    );
    let header_w = area.width.saturating_sub(4);
    let cat_suffix = if detail.event.is_test && !detail.event.categories.is_empty() {
        format!(
            " • {}: {}",
            locale.t(TextKey::LabelCategories),
            detail.event.categories.join(", ")
        )
    } else {
        String::new()
    };
    let header_lines = vec![
        Line::from(Span::styled(
            format!(
                " {}",
                truncate_with_ellipsis(
                    &format!(
                        "{tag}{} ({}) — {} {}",
                        detail.event.name,
                        detail.event.short_name,
                        detail.category_name,
                        detail.season_year
                    ),
                    header_w
                )
            ),
            theme.brand_title(),
        )),
        Line::from(Span::styled(
            format!(
                " {}",
                truncate_with_ellipsis(
                    &format!(
                        "{} • {}{cat_suffix}",
                        detail.event.circuit_name,
                        locale.t(detail.weekend_format.label_key())
                    ),
                    header_w
                )
            ),
            theme.muted(),
        )),
    ];
    let banner = Paragraph::new(header_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base()),
        )
        .style(theme.base());
    frame.render_widget(banner, area);
}

fn build_event_session_row(app: &TuiApp, s: &SessionSummary, col_widths: &[u16]) -> Row<'static> {
    let theme = app.theme;
    let cond_raw = s
        .weather
        .as_ref()
        .filter(|w| !w.is_empty())
        .map(format_weather_compact)
        .or_else(|| s.conditions.clone())
        .unwrap_or_else(|| "-".to_owned());

    let notes_raw = format_session_notes(s);

    Row::new([
        Cell::from(Span::styled(
            truncate_with_ellipsis(&s.short_label, col_widths.first().copied().unwrap_or(8)),
            theme.brand_title(),
        )),
        Cell::from(truncate_with_ellipsis(
            s.status.as_deref().unwrap_or("-"),
            col_widths.get(1).copied().unwrap_or(11),
        )),
        Cell::from(truncate_with_ellipsis(
            &cond_raw,
            col_widths.get(2).copied().unwrap_or(28),
        )),
        Cell::from(Span::styled(
            truncate_with_ellipsis(&notes_raw, col_widths.get(3).copied().unwrap_or(18)),
            theme.cutoff_line(),
        )),
    ])
}

fn format_session_notes(s: &SessionSummary) -> String {
    let mut notes = Vec::new();
    if let Some(target) = s.grid_target {
        let lbl = match target {
            GridTarget::UnifiedSprintAndGrandPrix => "Sprint + GP Grid",
            GridTarget::SprintOnly => "Sprint Grid",
            GridTarget::GrandPrixOnly => "GP Grid",
        };
        notes.push(lbl.to_owned());
    }
    if let Some(cut) = &s.qualifying_cutoff {
        notes.push(format!(
            "Top {} → {}",
            cut.direct_advancers, cut.target_phase
        ));
    }
    if notes.is_empty() {
        "-".to_owned()
    } else {
        notes.join(" • ")
    }
}

fn render_event_side_panel(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    detail: &EventDetail,
) {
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

    let has_title = !detail.event.circuit_name.trim().is_empty() && inner.height >= 8;
    let max_img_h = u16::try_from(u32::from(inner.height) * 42 / 100)
        .unwrap_or(10)
        .max(4)
        .min(inner.height.saturating_sub(if has_title { 7 } else { 5 }));
    let img_h = compute_circuit_box_height(
        app,
        detail.circuit_image_url.as_deref(),
        inner.width,
        max_img_h,
    );
    let legend_rows = u16::from(img_h >= 3 && inner.width >= 8);
    let title_rows = u16::from(has_title && legend_rows > 0);
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(img_h.saturating_add(title_rows).saturating_add(legend_rows)),
            Constraint::Length(1),
            Constraint::Min(3),
        ])
        .split(inner);

    render_circuit_with_caption_and_legend(
        frame,
        sections[0],
        app,
        has_title.then_some(detail.event.circuit_name.as_str()),
        detail.circuit_image_url.as_deref(),
        &detail.event.circuit_name,
    );

    let idx = app.event_sessions_table.selected().unwrap_or(0);
    let selected_session = detail.sessions.get(idx);
    let active_weather = selected_session
        .and_then(|s| s.weather.as_ref())
        .filter(|w| !w.is_empty())
        .or_else(|| {
            detail
                .sessions
                .iter()
                .rev()
                .find_map(|s| s.weather.as_ref().filter(|w| !w.is_empty()))
        });

    let mut lines = Vec::new();
    if let Some(dual) = selected_session.and_then(|s| s.dual_start_time_at(app.current_utc())) {
        lines.push(Line::from(Span::styled(
            locale.t(TextKey::LabelSessionSchedule),
            theme.table_header(),
        )));
        lines.extend(dual_time_detail_lines(app, &dual));
        lines.push(Line::default());
    }
    if let Some(weather) = active_weather {
        lines.extend(weather_detail_lines(app, weather));
        lines.push(Line::default());
    }

    let show_grid = selected_session
        .is_some_and(|s| matches!(s.kind, SessionKind::Race | SessionKind::Sprint))
        && !detail.starting_grid.is_empty();

    if show_grid {
        append_full_starting_grid(&mut lines, app, detail, sections[1]);
    } else if let Some(session) = selected_session {
        lines.push(Line::from(Span::styled(
            format!(
                "{} — {}",
                locale.t(TextKey::ColSession),
                session.short_label
            ),
            theme.table_header(),
        )));
        if let Some(status) = &session.status {
            lines.push(Line::from(format!(
                "  {}: {status}",
                locale.t(TextKey::ColStatus)
            )));
        }
        let notes = format_session_notes(session);
        if notes != "-" {
            lines.push(Line::from(Span::styled(
                format!("  {notes}"),
                theme.cutoff_line(),
            )));
        }
    }

    render_scrollable_details(frame, area, sections[2], app, lines);
}

fn append_full_starting_grid(
    lines: &mut Vec<Line<'static>>,
    app: &TuiApp,
    detail: &EventDetail,
    panel_area: Rect,
) {
    let locale = app.locale;
    let theme = app.theme;
    if detail.starting_grid.is_empty() {
        return;
    }

    let grid_title = format!(
        "{} ({})",
        locale.t(TextKey::TitleStartingGrid),
        detail.starting_grid.len()
    );
    lines.push(Line::from(Span::styled(grid_title, theme.table_header())));

    let name_max_w = panel_area.width.saturating_sub(6);
    for g in &detail.starting_grid {
        let tag = format_country_prefix(
            app.emoji_flags,
            g.flag_emoji.as_deref(),
            g.country_iso.as_deref(),
        );
        let label = truncate_with_ellipsis(&format!("{tag}{}", g.rider_name), name_max_w);
        lines.push(Line::from(vec![
            Span::styled(format!(" {:>2}. ", g.position), theme.muted()),
            Span::styled("▎", theme.official_accent(g.color)),
            Span::raw(label),
        ]));
    }
}

fn render_session_classification(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let Some(cls) = app.session_classification.clone() else {
        let msg = if app.is_loading {
            locale.t(TextKey::StatusLoading)
        } else {
            locale.t(TextKey::MsgNoData)
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border())
            .style(theme.base())
            .title(Span::styled(
                format!(" {} ", locale.t(TextKey::TitleSessionClassification)),
                theme.brand_title(),
            ));
        frame.render_widget(Paragraph::new(format!(" {msg}")).block(block), area);
        return;
    };

    let (main_area, side_area) = split_main_and_side(area);
    render_session_table(frame, main_area, app, &cls);

    if let Some(side) = side_area {
        render_session_side_panel(frame, side, app, &cls);
    }
}

fn render_session_table(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    cls: &SessionClassification,
) {
    let locale = app.locale;
    let theme = app.theme;

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(6)])
        .split(area);

    render_session_banner(frame, layout[0], app, cls);

    let speed_header = match cls.speed_kind {
        SpeedKind::Average => locale.t(TextKey::ColAvgSpeed),
        SpeedKind::Top => locale.t(TextKey::ColTopSpeed),
    };

    let widths = [
        Constraint::Length(4),
        Constraint::Length(5),
        Constraint::Min(21),
        Constraint::Min(18),
        Constraint::Length(10),
        Constraint::Length(8),
        Constraint::Length(5),
        Constraint::Length(9),
        Constraint::Length(4),
    ];
    let col_widths = resolve_table_col_widths(layout[1], &widths);

    let header = Row::new([
        Cell::from(locale.t(TextKey::ColPos)),
        Cell::from(locale.t(TextKey::ColNum)),
        Cell::from(locale.t(TextKey::ColRider)),
        Cell::from(locale.t(TextKey::ColTeam)),
        Cell::from(locale.t(TextKey::ColTime)),
        Cell::from(locale.t(TextKey::ColGap)),
        Cell::from(locale.t(TextKey::ColLaps)),
        Cell::from(speed_header),
        Cell::from(locale.t(TextKey::ColPoints)),
    ])
    .style(theme.table_header());

    let cutoff_after = cls
        .session
        .qualifying_cutoff
        .as_ref()
        .map(|c| (usize::from(c.direct_advancers), c.target_phase.as_str()));

    let grouped = group_classification_rows(cls);
    let (rows, visual_row_of_logical, section_headers) =
        build_classification_rows(app, cls, &grouped, cutoff_after, &col_widths);

    // Map logical rider selection into the exact visual table row (skipping cutoff & group headers).
    let mut visual_state = TableState::default();
    if let Some(sel) = app.session_table.selected()
        && let Some(&visual_idx) = visual_row_of_logical.get(sel)
    {
        visual_state.select(Some(visual_idx));
    }

    let total_visual_rows = rows.len();
    let table = Table::new(rows, widths)
        .header(header)
        .column_spacing(TABLE_COL_SPACING)
        .row_highlight_style(theme.selected_row())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base()),
        )
        .style(theme.base());
    frame.render_stateful_widget(table, layout[1], &mut visual_state);
    app.hit_map.set_mapped_table(
        layout[1],
        visual_state.offset(),
        invert_visual_row_map(total_visual_rows, &visual_row_of_logical),
        false,
    );
    render_table_section_headers(
        frame,
        layout[1],
        visual_state.offset(),
        &section_headers,
        app,
    );
    render_table_scrollbar(
        frame,
        layout[1],
        total_visual_rows,
        visual_state.offset(),
        app,
    );
}

fn render_session_banner(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &TuiApp,
    cls: &SessionClassification,
) {
    let locale = app.locale;
    let theme = app.theme;
    let weather_line = cls
        .session
        .weather
        .as_ref()
        .filter(|w| !w.is_empty())
        .map(format_weather_compact)
        .or_else(|| cls.session.conditions.clone())
        .unwrap_or_else(|| locale.t(cls.weekend_format.label_key()).to_owned());

    let banner_w = area.width.saturating_sub(4);
    let banner_lines = vec![
        Line::from(Span::styled(
            format!(
                " {}",
                truncate_with_ellipsis(
                    &format!(
                        "{} — {} {} ({}, {})",
                        locale.t(TextKey::TitleSessionClassification),
                        cls.event_name,
                        cls.session.short_label,
                        cls.category_name,
                        cls.season_year
                    ),
                    banner_w
                )
            ),
            theme.brand_title(),
        )),
        Line::from(Span::styled(
            format!(" {}", truncate_with_ellipsis(&weather_line, banner_w)),
            theme.muted(),
        )),
    ];
    let banner = Paragraph::new(banner_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base()),
        )
        .style(theme.base());
    frame.render_widget(banner, area);
}

fn group_classification_rows(cls: &SessionClassification) -> GroupedRiderIndices {
    GroupedRiderIndices::partition(cls.rows.len(), |idx| {
        let row = &cls.rows[idx];
        classify_rider_group(row.position, row.status.as_deref())
    })
}

type GroupedClassificationRows = (
    Vec<Row<'static>>,
    Vec<usize>,
    Vec<(usize, NonClassifiedGroup)>,
);

fn build_classification_rows(
    app: &TuiApp,
    cls: &SessionClassification,
    grouped: &GroupedRiderIndices,
    cutoff_after: Option<(usize, &str)>,
    col_widths: &[u16],
) -> GroupedClassificationRows {
    let theme = app.theme;
    let rider_w = col_widths.get(2).copied().unwrap_or(21).saturating_sub(1);
    let team_w = col_widths.get(3).copied().unwrap_or(18);
    let time_w = col_widths.get(4).copied().unwrap_or(10);
    let gap_w = col_widths.get(5).copied().unwrap_or(8);

    let mut rows = Vec::with_capacity(cls.rows.len() + 1 + grouped.groups.len() * 2);
    let mut visual_row_of_logical = Vec::with_capacity(cls.rows.len());
    let mut section_headers = Vec::with_capacity(grouped.groups.len());

    let selected = app.session_table.selected();
    let hovered = app.hovered_table_row();

    for (classified_pos, &orig_idx) in grouped.classified.iter().enumerate() {
        let row = &cls.rows[orig_idx];
        let logical_idx = visual_row_of_logical.len();
        visual_row_of_logical.push(rows.len());
        let built =
            build_single_classification_row(app, row, rider_w, team_w, time_w, gap_w, false);
        rows.push(style_row_hover(
            built,
            logical_idx,
            selected,
            hovered,
            theme,
            false,
        ));

        if let Some((advancers, target)) = cutoff_after
            && classified_pos + 1 == advancers
            && classified_pos + 1 < grouped.classified.len()
        {
            let sep = format!("┄┄ Top {advancers} → {target} ┄┄");
            rows.push(
                Row::new([
                    Cell::from("───"),
                    Cell::from("────"),
                    Cell::from(Span::styled(
                        truncate_with_ellipsis(&sep, rider_w.saturating_add(1)),
                        theme.cutoff_line(),
                    )),
                    Cell::from("─".repeat(usize::from(team_w).min(18))),
                    Cell::from("─────────"),
                    Cell::from("───────"),
                    Cell::from("────"),
                    Cell::from("────────"),
                    Cell::from("───"),
                ])
                .style(theme.cutoff_line()),
            );
        }
    }

    for (group, indices) in &grouped.groups {
        if !rows.is_empty() {
            rows.push(Row::new([Cell::from("")]));
        }
        section_headers.push((rows.len(), *group));
        // 1-row placeholder rendered flush-left across full table width by `render_table_section_headers`.
        rows.push(Row::new([Cell::from("")]));
        for &orig_idx in indices {
            let row = &cls.rows[orig_idx];
            let logical_idx = visual_row_of_logical.len();
            visual_row_of_logical.push(rows.len());
            let built =
                build_single_classification_row(app, row, rider_w, team_w, time_w, gap_w, true);
            rows.push(style_row_hover(
                built,
                logical_idx,
                selected,
                hovered,
                theme,
                true,
            ));
        }
    }

    (rows, visual_row_of_logical, section_headers)
}

fn build_single_classification_row(
    app: &TuiApp,
    row: &ClassificationRow,
    rider_w: u16,
    team_w: u16,
    time_w: u16,
    gap_w: u16,
    dimmed: bool,
) -> Row<'static> {
    let theme = app.theme;
    let pos = row.position.map_or_else(
        || row.status.as_deref().unwrap_or("NC").to_owned(),
        |p| format!("{p:>2}"),
    );
    let num = row
        .rider_number
        .map_or_else(|| " -- ".to_owned(), |n| format!(" {n:>2} "));
    let tag = format_country_prefix(
        app.emoji_flags,
        row.flag_emoji.as_deref(),
        row.country_iso.as_deref(),
    );
    let rider_text = truncate_with_ellipsis(&format!("{tag}{}", row.rider_name), rider_w);
    let speed = row
        .speed_kmh
        .map_or_else(|| "-".to_owned(), |s| format!("{s:.1}"));
    let pts = row
        .points
        .map_or_else(|| "-".to_owned(), |p| format!("{p:.0}"));

    let built = Row::new([
        Cell::from(truncate_with_ellipsis(&pos, 4)),
        Cell::from(Line::from(Span::styled(
            num,
            theme.official_badge(row.color),
        ))),
        Cell::from(Line::from(vec![
            Span::styled("▎", theme.official_accent(row.color)),
            Span::raw(rider_text),
        ])),
        Cell::from(truncate_with_ellipsis(
            row.team_name.as_deref().unwrap_or("-"),
            team_w,
        )),
        Cell::from(truncate_with_ellipsis(
            row.time_or_best_lap.as_deref().unwrap_or("-"),
            time_w,
        )),
        Cell::from(truncate_with_ellipsis(
            row.gap_first.as_deref().unwrap_or("-"),
            gap_w,
        )),
        Cell::from(
            row.total_laps
                .map_or_else(|| "-".to_owned(), |l| l.to_string()),
        ),
        Cell::from(speed),
        Cell::from(pts),
    ]);
    if dimmed {
        built.style(theme.dimmed_row())
    } else {
        built
    }
}

#[allow(clippy::too_many_lines)]
fn render_session_side_panel(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    cls: &SessionClassification,
) {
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

    let circuit_url = app
        .event_detail
        .as_ref()
        .and_then(|d| d.circuit_image_url.clone());
    let circuit_name = app
        .event_detail
        .as_ref()
        .map(|d| d.event.circuit_name.clone())
        .filter(|s| !s.trim().is_empty());
    let has_title = circuit_name.is_some() && inner.height >= 8;
    let max_img_h = u16::try_from(u32::from(inner.height) * 40 / 100)
        .unwrap_or(10)
        .max(4)
        .min(inner.height.saturating_sub(if has_title { 7 } else { 5 }));
    let img_h = compute_circuit_box_height(app, circuit_url.as_deref(), inner.width, max_img_h);
    let legend_rows = u16::from(img_h >= 3 && inner.width >= 8);
    let title_rows = u16::from(has_title && legend_rows > 0);
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(img_h.saturating_add(title_rows).saturating_add(legend_rows)),
            Constraint::Length(1),
            Constraint::Min(3),
        ])
        .split(inner);

    render_circuit_with_caption_and_legend(
        frame,
        sections[0],
        app,
        has_title.then_some(circuit_name.as_deref()).flatten(),
        circuit_url.as_deref(),
        &cls.event_name,
    );

    let mut lines = Vec::new();
    let mut nav_links = Vec::new();
    if let Some(weather) = cls.session.weather.as_ref().filter(|w| !w.is_empty()) {
        lines.extend(weather_detail_lines(app, weather));
        lines.push(Line::default());
    }

    let grouped = group_classification_rows(cls);
    let idx = app.session_table.selected().unwrap_or(0);
    if let Some(r) = grouped
        .logical_order
        .get(idx)
        .and_then(|&orig| cls.rows.get(orig))
    {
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
            &mut lines,
            &mut nav_links,
            vec![badge, Span::raw(format!(" {tag}"))],
            r.rider_name.clone(),
            NavTarget::Rider {
                name: r.rider_name.clone(),
                season: Some(cls.season_year),
                category: Some(app.selected_category.clone()),
            },
            app,
        );
        if let Some(team) = &r.team_name {
            push_detail_link_line(
                &mut lines,
                &mut nav_links,
                vec![Span::raw("  ")],
                team.clone(),
                NavTarget::Team {
                    name: team.clone(),
                    season: Some(cls.season_year),
                    category: Some(app.selected_category.clone()),
                },
                app,
            );
        }
        if let Some(ctor) = &r.constructor_name {
            lines.push(Line::from(Span::styled(format!("  {ctor}"), theme.muted())));
        }
        if let Some(time) = &r.time_or_best_lap {
            lines.push(Line::from(format!(
                "  {}: {time}",
                locale.t(TextKey::ColTime)
            )));
        }
        if let Some(speed) = r.speed_kmh {
            let lbl = match cls.speed_kind {
                SpeedKind::Average => locale.t(TextKey::ColAvgSpeed),
                SpeedKind::Top => locale.t(TextKey::ColTopSpeed),
            };
            lines.push(Line::from(format!("  {lbl}: {speed:.1}")));
        }
    }

    render_scrollable_details_with_links(frame, area, sections[2], app, lines, &nav_links);
}
