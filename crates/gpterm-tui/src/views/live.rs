//! Live Timing Tower view (`Tab::Live`) with official 24-bit MotoGP rider/team badges,
//! smart live/standby polling indicator, live `TrackWeather` enrichment, upcoming session/event
//! countdown, and adaptive circuit/rider panel.

use std::fmt::Write as _;

use gpterm_api::SeasonYear;
use gpterm_core::{
    LiveSessionState, NonClassifiedGroup, TextKey, UpcomingSchedule, classify_rider_group,
    format_countdown,
};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState};

use crate::app::TuiApp;
use crate::input::NavTarget;
use crate::views::{
    DetailLineLink, GroupedRiderIndices, TABLE_COL_SPACING, compute_circuit_box_height,
    dual_time_detail_lines, format_country_prefix, invert_visual_row_map, push_detail_link_line,
    render_circuit_with_legend, render_scrollable_details_with_links, render_table_scrollbar,
    render_table_section_headers, resolve_table_col_widths, split_main_and_side, style_row_hover,
    truncate_with_ellipsis, weather_detail_lines,
};

/// Renders the Live Timing Tower tab.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let (main_area, side_area) = split_main_and_side(area);
    render_live_table(frame, main_area, app, side_area.is_some());

    if let Some(side) = side_area {
        render_side_panel(frame, side, app);
    }
}

fn render_live_table(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp, has_side_panel: bool) {
    let locale = app.locale;
    let theme = app.theme;

    let Some(snapshot) = app.live.clone() else {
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
                format!(" {} ", locale.t(TextKey::TitleLiveTiming)),
                theme.brand_title(),
            ));
        frame.render_widget(Paragraph::new(format!(" {msg}")).block(block), area);
        return;
    };

    let banner_height = if snapshot.next_up.is_some() { 4 } else { 3 };
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(banner_height), Constraint::Min(5)])
        .split(area);

    render_live_banner(frame, layout[0], app, &snapshot, !has_side_panel);

    let widths = [
        Constraint::Length(4),
        Constraint::Length(5),
        Constraint::Min(22),
        Constraint::Min(18),
        Constraint::Length(11),
        Constraint::Length(9),
        Constraint::Length(5),
        Constraint::Length(6),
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
        Cell::from(locale.t(TextKey::ColStatus)),
    ])
    .style(theme.table_header());

    let grouped = group_live_riders(&snapshot);
    let (rows, visual_row_of_logical, section_headers) =
        build_live_rows(app, &snapshot, &grouped, &col_widths);

    let mut visual_state = TableState::default();
    if let Some(sel) = app.live_table.selected()
        && let Some(&visual_idx) = visual_row_of_logical.get(sel)
    {
        visual_state.select(Some(visual_idx));
    }

    let table_title_key = live_table_title_key(snapshot.session_state());
    let auto_badge = format_live_refresh_badge(app, &snapshot);
    let auto_style = if app.is_live_polling_active() {
        theme.cutoff_line()
    } else {
        theme.muted()
    };

    let total_visual_rows = rows.len();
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
                    format!(" {} ", locale.t(table_title_key)),
                    theme.brand_title(),
                ))
                .title_top(
                    Line::from(Span::styled(format!(" {auto_badge} "), auto_style)).right_aligned(),
                ),
        )
        .style(theme.base());

    frame.render_stateful_widget(table, layout[1], &mut visual_state);
    let offset = visual_state.offset();
    let row_map = invert_visual_row_map(total_visual_rows, &visual_row_of_logical);
    app.hit_map
        .set_mapped_table(layout[1], offset, row_map, false);
    render_table_section_headers(frame, layout[1], offset, &section_headers, app);
    render_table_scrollbar(frame, layout[1], total_visual_rows, offset, app);
}

const fn live_table_title_key(state: LiveSessionState) -> TextKey {
    match state {
        LiveSessionState::Live => TextKey::TitleLiveTiming,
        LiveSessionState::Finished => TextKey::TitleLastSessionFinished,
        LiveSessionState::RedFlag => TextKey::TitleLiveRedFlag,
        LiveSessionState::Interrupted => TextKey::TitleLiveInterrupted,
        LiveSessionState::Delayed => TextKey::TitleLiveDelayed,
    }
}

fn render_live_banner(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &TuiApp,
    snapshot: &gpterm_core::domain::LiveTimingSnapshot,
    include_next_schedule: bool,
) {
    let locale = app.locale;
    let theme = app.theme;

    let (badge_word, badge_style) = match snapshot.session_state() {
        LiveSessionState::Live => (locale.t(TextKey::BadgeLive), theme.live_badge()),
        LiveSessionState::Finished => (locale.t(TextKey::BadgeFinished), theme.finished_badge()),
        LiveSessionState::RedFlag => (locale.t(TextKey::BadgeRedFlag), theme.red_flag_badge()),
        LiveSessionState::Interrupted => (
            locale.t(TextKey::BadgeInterrupted),
            theme.warning_pill_badge(),
        ),
        LiveSessionState::Delayed => (locale.t(TextKey::BadgeDelayed), theme.warning_pill_badge()),
    };
    let badge_text = format!(" {badge_word} ");
    let badge_box_w = u16::try_from(Span::raw(&badge_text).width()).unwrap_or(10);

    let next_label = snapshot.next_up.as_ref().map(|next| {
        if next.is_next_event {
            locale.t(TextKey::LabelNextEvent)
        } else {
            locale.t(TextKey::LabelNextSession)
        }
    });
    let next_label_w =
        next_label.map_or(0, |lbl| u16::try_from(Span::raw(lbl).width()).unwrap_or(10));

    // Align the left edge of the colored pill box (col 1) with `Next Event` / `Next Session` (col 1),
    // and align both descriptions to the exact same right column (`3 + left_col_w`).
    let left_col_w = badge_box_w.max(next_label_w);
    let badge_gap = usize::from(left_col_w.saturating_sub(badge_box_w)) + 2;

    let flag = format_country_prefix(
        app.emoji_flags,
        snapshot.flag_emoji.as_deref(),
        snapshot.country_iso.as_deref(),
    );
    let rem = snapshot
        .remaining
        .as_deref()
        .filter(|r| !r.is_empty() && *r != "0")
        .map_or_else(String::new, |r| format!(" • {r}"));

    let event_desc = format!(
        "{flag}{} — {} ({}) • {}{rem}",
        snapshot.event_name, snapshot.session_shortname, snapshot.category, snapshot.circuit_name
    );
    let inner_w = area.width.saturating_sub(2);
    let desc_max_w = inner_w.saturating_sub(left_col_w.saturating_add(4));
    let fitted_desc = if desc_max_w >= 8 {
        truncate_with_ellipsis(&event_desc, desc_max_w)
    } else {
        event_desc
    };

    let mut lines = vec![Line::from(vec![
        Span::raw(" "),
        Span::styled(badge_text, badge_style),
        Span::raw(" ".repeat(badge_gap)),
        Span::raw(fitted_desc),
    ])];

    if let (Some(next), Some(lbl)) = (&snapshot.next_up, next_label) {
        let next_gap = usize::from(left_col_w.saturating_sub(next_label_w)) + 2;
        let body = format_upcoming_banner_body(app, next, include_next_schedule);
        let fitted_body = if desc_max_w >= 8 {
            truncate_with_ellipsis(&body, desc_max_w)
        } else {
            body
        };
        lines.push(Line::from(vec![
            Span::raw(" "),
            Span::styled(lbl, theme.cutoff_line()),
            Span::raw(" ".repeat(next_gap)),
            Span::styled(fitted_body, theme.cutoff_line()),
        ]));
    }

    let banner = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base()),
        )
        .style(theme.base());
    frame.render_widget(banner, area);
}

fn format_upcoming_banner_body(
    app: &TuiApp,
    next: &UpcomingSchedule,
    include_schedule: bool,
) -> String {
    let locale = app.locale;
    let mut target = Vec::new();
    if next.is_next_event && !next.event_name.is_empty() {
        let flag = format_country_prefix(
            app.emoji_flags,
            next.flag_emoji.as_deref(),
            next.country_iso.as_deref(),
        );
        let mut ev_part = format!("{flag}{}", next.event_name);
        if next.category_name.is_none() && !next.event_categories.is_empty() {
            let _ = write!(ev_part, " ({})", next.event_categories.join(", "));
        }
        target.push(ev_part);
    }
    let session_part = match (&next.category_name, &next.session_label) {
        (Some(cat), Some(sess)) => Some(format!("{cat} {sess}")),
        (None, Some(sess)) => Some(sess.clone()),
        (Some(cat), None) => Some(cat.clone()),
        (None, None) => None,
    };
    if let Some(part) = session_part {
        target.push(part);
    }

    let mut summary = target.join(" — ");
    if next.is_next_event
        && let Some(circuit) = &next.circuit_name
    {
        let _ = write!(summary, " • {circuit}");
    }
    if include_schedule {
        let now = app.current_utc();
        if let Some(dual) = next.dual_start_time_at(now) {
            let compact = dual.compact_banner(locale.t(TextKey::SuffixTrackShort));
            let _ = write!(summary, " ({compact})");
        } else if let Some(local_start) = next.formatted_local_start_at(now) {
            let _ = write!(summary, " ({local_start})");
        }
        if let Some(secs) = next.seconds_until_start(now) {
            let _ = write!(summary, " • {}", format_countdown(secs, locale));
        }
    }
    summary
}

fn group_live_riders(snapshot: &gpterm_core::domain::LiveTimingSnapshot) -> GroupedRiderIndices {
    GroupedRiderIndices::partition(snapshot.riders.len(), |idx| {
        let rider = &snapshot.riders[idx];
        classify_rider_group(rider.position, rider.status.as_deref())
    })
}

type GroupedTableRows = (
    Vec<Row<'static>>,
    Vec<usize>,
    Vec<(usize, NonClassifiedGroup)>,
);

fn build_live_rows(
    app: &TuiApp,
    snapshot: &gpterm_core::domain::LiveTimingSnapshot,
    grouped: &GroupedRiderIndices,
    col_widths: &[u16],
) -> GroupedTableRows {
    let mut rows = Vec::with_capacity(snapshot.riders.len() + grouped.groups.len() * 2);
    let mut visual_row_of_logical = Vec::with_capacity(snapshot.riders.len());
    let mut section_headers = Vec::with_capacity(grouped.groups.len());

    let selected = app.live_table.selected();
    let hovered = app.hovered_table_row();

    for &orig_idx in &grouped.classified {
        let logical_idx = visual_row_of_logical.len();
        visual_row_of_logical.push(rows.len());
        let row = build_live_row(app, &snapshot.riders[orig_idx], col_widths, false);
        rows.push(style_row_hover(
            row,
            logical_idx,
            selected,
            hovered,
            app.theme,
            false,
        ));
    }

    for (group, indices) in &grouped.groups {
        if !rows.is_empty() {
            rows.push(Row::new([Cell::from("")]));
        }
        section_headers.push((rows.len(), *group));
        // 1-row placeholder rendered flush-left across full table width by `render_table_section_headers`.
        rows.push(Row::new([Cell::from("")]));
        for &orig_idx in indices {
            let logical_idx = visual_row_of_logical.len();
            visual_row_of_logical.push(rows.len());
            let row = build_live_row(app, &snapshot.riders[orig_idx], col_widths, true);
            rows.push(style_row_hover(
                row,
                logical_idx,
                selected,
                hovered,
                app.theme,
                true,
            ));
        }
    }

    (rows, visual_row_of_logical, section_headers)
}

fn build_live_row(
    app: &TuiApp,
    rider: &gpterm_core::domain::LiveRiderRow,
    col_widths: &[u16],
    dimmed: bool,
) -> Row<'static> {
    let theme = app.theme;
    let locale = app.locale;
    let pos = rider
        .position
        .map_or_else(|| "NC".to_owned(), |p| format!("{p:>2}"));
    let num_badge = Span::styled(
        format!(" {:>2} ", rider.rider_number),
        theme.official_badge(rider.color),
    );
    let flag = format_country_prefix(
        app.emoji_flags,
        rider.flag_emoji.as_deref(),
        rider.nation.as_deref(),
    );
    let rider_w = col_widths.get(2).copied().unwrap_or(22).saturating_sub(1);
    let rider_text = truncate_with_ellipsis(&format!("{flag}{}", rider.rider_name), rider_w);
    let rider_line = Line::from(vec![
        Span::styled("▎", theme.official_accent(rider.color)),
        Span::raw(rider_text),
    ]);

    let team_raw = rider
        .team_name
        .as_deref()
        .or(rider.bike_name.as_deref())
        .unwrap_or("-");
    let team_text = truncate_with_ellipsis(team_raw, col_widths.get(3).copied().unwrap_or(18));

    let status_cell = if rider.on_pit {
        Cell::from(Span::styled(
            locale.t(TextKey::BadgePit),
            theme.warning_badge(),
        ))
    } else {
        Cell::from(truncate_with_ellipsis(
            rider.status.as_deref().unwrap_or("-"),
            col_widths.get(7).copied().unwrap_or(6),
        ))
    };

    let built = Row::new([
        Cell::from(pos),
        Cell::from(Line::from(num_badge)),
        Cell::from(rider_line),
        Cell::from(team_text),
        Cell::from(truncate_with_ellipsis(
            rider.best_lap.as_deref().unwrap_or("-"),
            col_widths.get(4).copied().unwrap_or(11),
        )),
        Cell::from(truncate_with_ellipsis(
            rider.gap_first.as_deref().unwrap_or("-"),
            col_widths.get(5).copied().unwrap_or(9),
        )),
        Cell::from(rider.laps.map_or_else(|| "-".to_owned(), |l| l.to_string())),
        status_cell,
    ]);
    if dimmed {
        built.style(theme.dimmed_row())
    } else {
        built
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

    let (asset_url, circuit_caption, info_lines, nav_links) =
        build_live_side_content(app, inner.width);

    let has_title = !circuit_caption.trim().is_empty() && inner.height >= 8;
    let max_img_h = u32::from(inner.height) * 40 / 100;
    let max_img_h = u16::try_from(max_img_h)
        .unwrap_or(10)
        .max(4)
        .min(inner.height.saturating_sub(if has_title { 7 } else { 5 }));
    let img_h = compute_circuit_box_height(app, asset_url.as_deref(), inner.width, max_img_h);
    let legend_rows = u16::from(img_h >= 3 && inner.width >= 8);
    let circuit_block_h = img_h.saturating_add(legend_rows);

    let (title_area, circuit_area, details_area) = if has_title {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(circuit_block_h),
                Constraint::Length(1),
                Constraint::Min(3),
            ])
            .split(inner);
        (Some(chunks[0]), chunks[1], chunks[3])
    } else {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(circuit_block_h),
                Constraint::Length(1),
                Constraint::Min(3),
            ])
            .split(inner);
        (None, chunks[0], chunks[2])
    };

    if let Some(t_area) = title_area {
        let title_line = Line::from(Span::styled(
            truncate_with_ellipsis(&circuit_caption, t_area.width),
            theme.table_header(),
        ))
        .centered();
        frame.render_widget(Paragraph::new(title_line).style(theme.base()), t_area);
    }

    render_circuit_with_legend(
        frame,
        circuit_area,
        app,
        asset_url.as_deref(),
        &circuit_caption,
    );

    render_scrollable_details_with_links(frame, area, details_area, app, info_lines, &nav_links);
}

fn build_live_side_content(
    app: &TuiApp,
    inner_width: u16,
) -> (
    Option<String>,
    String,
    Vec<Line<'static>>,
    Vec<DetailLineLink>,
) {
    let locale = app.locale;
    let theme = app.theme;

    let Some(snapshot) = &app.live else {
        return (
            None,
            locale.t(TextKey::TitleLiveTiming).to_owned(),
            vec![Line::from(locale.t(TextKey::MsgNoData))],
            Vec::new(),
        );
    };

    let live_cat_slug = {
        let cleaned = snapshot
            .category
            .replace('™', "")
            .trim()
            .to_ascii_lowercase();
        (!cleaned.is_empty()).then_some(cleaned)
    };
    let mut lines = Vec::new();
    let mut nav_links = Vec::new();

    if !snapshot.event_name.trim().is_empty() {
        let ev_flag = format_country_prefix(
            app.emoji_flags,
            snapshot.flag_emoji.as_deref(),
            snapshot.country_iso.as_deref(),
        );
        let prefix = if ev_flag.is_empty() {
            Vec::new()
        } else {
            vec![Span::raw(ev_flag)]
        };
        push_detail_link_line(
            &mut lines,
            &mut nav_links,
            prefix,
            snapshot.event_name.clone(),
            NavTarget::CalendarEvent {
                event_query: snapshot.event_name.clone(),
                season: None,
                category: live_cat_slug.clone(),
            },
            app,
        );
    }
    lines.extend(format_live_detail_refresh_lines(app, snapshot));

    if let Some(weather) = snapshot.weather.as_ref().filter(|w| !w.is_empty()) {
        lines.push(Line::default());
        lines.extend(weather_detail_lines(app, weather));
    }

    let grouped = group_live_riders(snapshot);
    let idx = app.live_table.selected().unwrap_or(0);
    if let Some(rider) = grouped
        .logical_order
        .get(idx)
        .and_then(|&orig| snapshot.riders.get(orig))
    {
        append_live_rider_lines(&mut lines, &mut nav_links, app, rider, live_cat_slug);
    }

    if let Some(next) = &snapshot.next_up {
        lines.push(Line::default());
        let sep_w = usize::from(inner_width.saturating_sub(2)).clamp(8, 36);
        lines.push(Line::from(Span::styled("─".repeat(sep_w), theme.border())));
        append_live_next_lines(&mut lines, &mut nav_links, app, next);
    }

    (
        snapshot.circuit_asset_url.clone(),
        snapshot.circuit_name.clone(),
        lines,
        nav_links,
    )
}

fn append_live_rider_lines(
    lines: &mut Vec<Line<'static>>,
    nav_links: &mut Vec<DetailLineLink>,
    app: &TuiApp,
    rider: &gpterm_core::domain::LiveRiderRow,
    live_cat_slug: Option<String>,
) {
    let theme = app.theme;
    lines.push(Line::default());
    let badge = Span::styled(
        format!(" #{} ", rider.rider_number),
        theme.official_badge(rider.color),
    );
    let flag = format_country_prefix(
        app.emoji_flags,
        rider.flag_emoji.as_deref(),
        rider.nation.as_deref(),
    );
    push_detail_link_line(
        lines,
        nav_links,
        vec![badge, Span::raw(format!(" {flag}"))],
        rider.rider_name.clone(),
        NavTarget::Rider {
            name: rider.rider_name.clone(),
            season: None,
            category: live_cat_slug.clone(),
        },
        app,
    );
    if let Some(team) = &rider.team_name {
        push_detail_link_line(
            lines,
            nav_links,
            vec![Span::raw("  ")],
            team.clone(),
            NavTarget::Team {
                name: team.clone(),
                season: None,
                category: live_cat_slug,
            },
            app,
        );
    }
    if let Some(best) = &rider.best_lap {
        lines.push(Line::from(format!("  Best: {best}")));
    }
    if let Some(last) = &rider.last_lap {
        lines.push(Line::from(format!("  Last: {last}")));
    }
}

fn append_live_next_lines(
    lines: &mut Vec<Line<'static>>,
    nav_links: &mut Vec<DetailLineLink>,
    app: &TuiApp,
    next: &UpcomingSchedule,
) {
    let locale = app.locale;
    let theme = app.theme;

    let heading = if next.is_next_event {
        locale.t(TextKey::LabelNextEvent)
    } else {
        locale.t(TextKey::LabelNext)
    };
    lines.push(Line::from(Span::styled(heading, theme.table_header())));
    if next.is_next_event && !next.event_name.is_empty() {
        let flag = format_country_prefix(
            app.emoji_flags,
            next.flag_emoji.as_deref(),
            next.country_iso.as_deref(),
        );
        let next_season = next
            .start_iso
            .as_deref()
            .and_then(|iso| iso.get(..4))
            .and_then(|y| y.parse::<u16>().ok())
            .map(SeasonYear::new);
        push_detail_link_line(
            lines,
            nav_links,
            vec![Span::raw(format!("  {flag}"))],
            next.event_name.clone(),
            NavTarget::CalendarEvent {
                event_query: next
                    .event_short_name
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| next.event_name.clone()),
                season: next_season,
                category: None,
            },
            app,
        );
        if let Some(circuit) = &next.circuit_name {
            lines.push(Line::from(Span::styled(
                format!("  {circuit}"),
                theme.muted(),
            )));
        }
        if next.category_name.is_none() && !next.event_categories.is_empty() {
            lines.push(Line::from(format!(
                "  {}: {}",
                locale.t(TextKey::LabelCategories),
                next.event_categories.join(", ")
            )));
        }
    }
    let session_desc = match (&next.category_name, &next.session_label) {
        (Some(cat), Some(sess)) => Some(format!("  {cat} — {sess}")),
        (None, Some(sess)) => Some(format!("  {sess}")),
        (Some(cat), None) => Some(format!("  {cat}")),
        (None, None) => None,
    };
    if let Some(desc) = session_desc {
        lines.push(Line::from(desc));
    }
    let now = app.current_utc();
    if let Some(dual) = next.dual_start_time_at(now) {
        lines.extend(dual_time_detail_lines(app, &dual));
    } else if let Some(local_start) = next.formatted_local_start_at(now) {
        lines.push(Line::from(Span::styled(
            format!("  {local_start}"),
            theme.muted(),
        )));
    }
    if let Some(secs) = next.seconds_until_start(now) {
        lines.push(Line::from(Span::styled(
            format!("  {}", format_countdown(secs, locale)),
            theme.cutoff_line(),
        )));
    }
}

fn format_live_refresh_badge(
    app: &TuiApp,
    snapshot: &gpterm_core::domain::LiveTimingSnapshot,
) -> String {
    let locale = app.locale;
    if !app.auto_refresh {
        return format!("[{}]", locale.t(TextKey::StatusAutoRefreshOff));
    }
    if app.is_live_polling_active() {
        let secs = (app.poll_interval_ms / 1_000).max(1);
        return format!("[Auto: {secs}s]");
    }
    let now = app.current_utc();
    if let Some(resume) = snapshot
        .next_up
        .as_ref()
        .and_then(|next| next.formatted_local_resume_time_at(now))
    {
        return format!("[{} • auto {resume}]", locale.t(TextKey::StatusStandby));
    }
    format!(
        "[{} • {}]",
        locale.t(TextKey::StatusStandby),
        locale.t(TextKey::AutoRefreshManualHint)
    )
}

fn format_live_detail_refresh_lines(
    app: &TuiApp,
    snapshot: &gpterm_core::domain::LiveTimingSnapshot,
) -> Vec<Line<'static>> {
    let locale = app.locale;
    let theme = app.theme;

    if !app.auto_refresh {
        return vec![Line::from(Span::styled(
            locale.t(TextKey::StatusAutoRefreshOff),
            theme.muted(),
        ))];
    }
    if app.is_live_polling_active() {
        let secs = (app.poll_interval_ms / 1_000).max(1);
        return vec![Line::from(vec![
            Span::styled(
                format!("{}: ", locale.t(TextKey::AutoRefreshLabel)),
                theme.table_header(),
            ),
            Span::raw(format!(
                "{} {secs}s",
                locale.t(TextKey::AutoRefreshEveryPrefix)
            )),
        ])];
    }
    let now = app.current_utc();
    if let Some(resume) = snapshot
        .next_up
        .as_ref()
        .and_then(|next| next.formatted_local_resume_time_at(now))
    {
        return vec![
            Line::from(vec![
                Span::styled(
                    format!("{}: ", locale.t(TextKey::AutoRefreshLabel)),
                    theme.table_header(),
                ),
                Span::styled(
                    format!("{} {resume}", locale.t(TextKey::AutoRefreshResumesPrefix)),
                    theme.muted(),
                ),
            ]),
            Line::from(Span::styled(
                format!("  ({})", locale.t(TextKey::AutoRefreshBeforeSession)),
                theme.muted(),
            )),
        ];
    }
    vec![Line::from(vec![
        Span::styled(
            format!("{}: ", locale.t(TextKey::AutoRefreshLabel)),
            theme.table_header(),
        ),
        Span::styled(locale.t(TextKey::AutoRefreshManualHint), theme.muted()),
    ])]
}
