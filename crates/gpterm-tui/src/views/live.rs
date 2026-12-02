//! Live Timing Tower view (`Tab::Live`) with official 24-bit MotoGP rider/team badges,
//! smart live/standby polling indicator, live `TrackWeather` enrichment, upcoming session/event
//! countdown, and adaptive circuit/rider panel.

use std::fmt::Write as _;

use gpterm_core::{
    LiveSessionState, NonClassifiedGroup, TextKey, UpcomingSchedule, classify_rider_group,
    format_countdown,
};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Wrap};

use crate::app::TuiApp;
use crate::views::{
    GroupedRiderIndices, TABLE_COL_SPACING, dual_time_detail_lines, format_country_prefix,
    render_circuit_with_legend, resolve_table_col_widths, split_main_and_side,
    truncate_with_ellipsis, weather_detail_lines,
};

/// Renders the Live Timing Tower tab.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let (main_area, side_area) = split_main_and_side(area);
    render_live_table(frame, main_area, app);

    if let Some(side) = side_area {
        render_side_panel(frame, side, app);
    }
}

fn render_live_table(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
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

    render_live_banner(frame, layout[0], app, &snapshot);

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
    let (rows, visual_row_of_logical) = build_live_rows(app, &snapshot, &grouped, &col_widths);

    let mut visual_state = TableState::default();
    if let Some(sel) = app.live_table.selected()
        && let Some(&visual_idx) = visual_row_of_logical.get(sel)
    {
        visual_state.select(Some(visual_idx));
    }

    let table_title_key = match snapshot.session_state() {
        LiveSessionState::Live => TextKey::TitleLiveTiming,
        LiveSessionState::Finished => TextKey::TitleLastSessionFinished,
        LiveSessionState::RedFlag => TextKey::TitleLiveRedFlag,
        LiveSessionState::Interrupted => TextKey::TitleLiveInterrupted,
        LiveSessionState::Delayed => TextKey::TitleLiveDelayed,
    };
    let auto_badge = format_live_refresh_badge(app, &snapshot);
    let auto_style = if app.is_live_polling_active() {
        theme.cutoff_line()
    } else {
        theme.muted()
    };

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
}

fn render_live_banner(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &TuiApp,
    snapshot: &gpterm_core::domain::LiveTimingSnapshot,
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
    let badge_word_w = u16::try_from(Span::raw(badge_word).width()).unwrap_or(8);

    let next_label = snapshot.next_up.as_ref().map(|next| {
        if next.is_next_event {
            locale.t(TextKey::LabelNextEvent)
        } else {
            locale.t(TextKey::LabelNextSession)
        }
    });
    let next_label_w =
        next_label.map_or(0, |lbl| u16::try_from(Span::raw(lbl).width()).unwrap_or(10));

    // Uniform left-column width so both the labels (col 2) AND descriptions (col 4 + label_col_w) align exactly.
    let label_col_w = badge_word_w.max(next_label_w);
    let badge_gap = usize::from(label_col_w.saturating_sub(badge_word_w)) + 1;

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
    let desc_max_w = inner_w.saturating_sub(label_col_w.saturating_add(5));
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
        let next_gap = usize::from(label_col_w.saturating_sub(next_label_w)) + 2;
        let body = format_upcoming_banner_body(app, next);
        let fitted_body = if desc_max_w >= 8 {
            truncate_with_ellipsis(&body, desc_max_w)
        } else {
            body
        };
        lines.push(Line::from(vec![
            Span::raw("  "),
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

fn format_upcoming_banner_body(app: &TuiApp, next: &UpcomingSchedule) -> String {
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
    summary
}

fn group_live_riders(snapshot: &gpterm_core::domain::LiveTimingSnapshot) -> GroupedRiderIndices {
    GroupedRiderIndices::partition(snapshot.riders.len(), |idx| {
        let rider = &snapshot.riders[idx];
        classify_rider_group(rider.position, rider.status.as_deref())
    })
}

fn build_live_rows(
    app: &TuiApp,
    snapshot: &gpterm_core::domain::LiveTimingSnapshot,
    grouped: &GroupedRiderIndices,
    col_widths: &[u16],
) -> (Vec<Row<'static>>, Vec<usize>) {
    let mut rows = Vec::with_capacity(snapshot.riders.len() + grouped.groups.len() * 2);
    let mut visual_row_of_logical = Vec::with_capacity(snapshot.riders.len());

    for &orig_idx in &grouped.classified {
        visual_row_of_logical.push(rows.len());
        rows.push(build_live_row(
            app,
            &snapshot.riders[orig_idx],
            col_widths,
            false,
        ));
    }

    let rider_w = col_widths.get(2).copied().unwrap_or(22);
    let team_w = col_widths.get(3).copied().unwrap_or(18);
    for (group, indices) in &grouped.groups {
        if !rows.is_empty() {
            rows.push(Row::default());
        }
        rows.push(build_live_group_header(app, *group, rider_w, team_w));
        for &orig_idx in indices {
            visual_row_of_logical.push(rows.len());
            rows.push(build_live_row(
                app,
                &snapshot.riders[orig_idx],
                col_widths,
                true,
            ));
        }
    }

    (rows, visual_row_of_logical)
}

fn build_live_group_header(
    app: &TuiApp,
    group: NonClassifiedGroup,
    rider_w: u16,
    team_w: u16,
) -> Row<'static> {
    let style = app.theme.non_classified_header(group);
    let header_text = truncate_with_ellipsis(app.locale.t(group.header_key()), rider_w);
    Row::new([
        Cell::from("───"),
        Cell::from("────"),
        Cell::from(Span::styled(header_text, style)),
        Cell::from("─".repeat(usize::from(team_w).min(18))),
        Cell::from("──────────"),
        Cell::from("────────"),
        Cell::from("────"),
        Cell::from("─────"),
    ])
    .style(style)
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

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(36), Constraint::Percentage(64)])
        .split(inner);

    let (asset_url, circuit_caption, info_lines) = build_live_side_content(app);

    render_circuit_with_legend(
        frame,
        sections[0],
        app,
        asset_url.as_deref(),
        &circuit_caption,
    );

    let details = Paragraph::new(info_lines)
        .style(theme.base())
        .wrap(Wrap { trim: true });
    frame.render_widget(details, sections[1]);
}

fn build_live_side_content(app: &TuiApp) -> (Option<String>, String, Vec<Line<'static>>) {
    let locale = app.locale;
    let theme = app.theme;

    let Some(snapshot) = &app.live else {
        return (
            None,
            locale.t(TextKey::TitleLiveTiming).to_owned(),
            vec![Line::from(locale.t(TextKey::MsgNoData))],
        );
    };

    let mut lines = vec![
        Line::from(Span::styled(
            snapshot.event_name.clone(),
            theme.brand_title(),
        )),
        Line::from(Span::styled(snapshot.circuit_name.clone(), theme.muted())),
    ];
    lines.extend(format_live_detail_refresh_lines(app, snapshot));

    if let Some(weather) = snapshot.weather.as_ref().filter(|w| !w.is_empty()) {
        lines.push(Line::default());
        lines.extend(weather_detail_lines(app, weather));
    }

    if let Some(next) = &snapshot.next_up {
        append_live_next_lines(&mut lines, app, next);
    }

    let grouped = group_live_riders(snapshot);
    let idx = app.live_table.selected().unwrap_or(0);
    if let Some(rider) = grouped
        .logical_order
        .get(idx)
        .and_then(|&orig| snapshot.riders.get(orig))
    {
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
        lines.push(Line::from(vec![
            badge,
            Span::raw(format!(" {flag}{}", rider.rider_name)),
        ]));
        if let Some(team) = &rider.team_name {
            lines.push(Line::from(format!("  {team}")));
        }
        if let Some(best) = &rider.best_lap {
            lines.push(Line::from(format!("  Best: {best}")));
        }
        if let Some(last) = &rider.last_lap {
            lines.push(Line::from(format!("  Last: {last}")));
        }
    }

    (
        snapshot.circuit_asset_url.clone(),
        snapshot.circuit_name.clone(),
        lines,
    )
}

fn append_live_next_lines(lines: &mut Vec<Line<'static>>, app: &TuiApp, next: &UpcomingSchedule) {
    let locale = app.locale;
    let theme = app.theme;

    lines.push(Line::default());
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
        lines.push(Line::from(format!("  {flag}{}", next.event_name)));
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
