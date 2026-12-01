//! Live Timing Tower view (`Tab::Live`) with official 24-bit MotoGP rider/team badges,
//! live status/auto-refresh header, and adaptive circuit/rider side panel.

use gpterm_core::TextKey;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap};

use crate::app::TuiApp;
use crate::views::{render_image_box, split_main_and_side};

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

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(5)])
        .split(area);

    render_live_banner(frame, layout[0], app, &snapshot);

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

    let rows: Vec<Row<'_>> = snapshot
        .riders
        .iter()
        .map(|rider| build_live_row(app, rider))
        .collect();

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

    let table = Table::new(rows, widths)
        .header(header)
        .row_highlight_style(theme.selected_row())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base())
                .title(Span::styled(
                    format!(" {} ", locale.t(TextKey::TitleLiveTiming)),
                    theme.brand_title(),
                )),
        )
        .style(theme.base());

    frame.render_stateful_widget(table, layout[1], &mut app.live_table);
}

fn render_live_banner(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &TuiApp,
    snapshot: &gpterm_core::domain::LiveTimingSnapshot,
) {
    let locale = app.locale;
    let theme = app.theme;

    let badge_span = if snapshot.is_live {
        Span::styled(
            format!(" {} ", locale.t(TextKey::BadgeLive)),
            theme.live_badge(),
        )
    } else {
        Span::styled(
            format!(" {} ", locale.t(TextKey::BadgeFinished)),
            theme.muted(),
        )
    };
    let flag = snapshot
        .flag_emoji
        .as_deref()
        .map_or_else(String::new, |f| format!("{f} "));
    let auto_status = if app.auto_refresh {
        locale.t(TextKey::StatusAutoRefreshOn)
    } else {
        locale.t(TextKey::StatusAutoRefreshOff)
    };
    let rem = snapshot
        .remaining
        .as_deref()
        .map_or_else(String::new, |r| format!(" • {r}"));

    let banner = Paragraph::new(Line::from(vec![
        Span::raw(" "),
        badge_span,
        Span::raw(format!(
            " {flag}{} — {} ({}) • {}{rem}  ",
            snapshot.event_name,
            snapshot.session_shortname,
            snapshot.category,
            snapshot.circuit_name
        )),
        Span::styled(format!("[{auto_status}]"), theme.muted()),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border())
            .style(theme.base()),
    )
    .style(theme.base());
    frame.render_widget(banner, area);
}

fn build_live_row<'a>(app: &TuiApp, rider: &'a gpterm_core::domain::LiveRiderRow) -> Row<'a> {
    let theme = app.theme;
    let locale = app.locale;
    let pos = rider
        .position
        .map_or_else(|| "NC".to_owned(), |p| format!("{p:>2}"));
    let num_badge = Span::styled(
        format!(" {:>2} ", rider.rider_number),
        theme.official_badge(rider.color),
    );
    let flag_prefix = rider
        .flag_emoji
        .as_deref()
        .map_or_else(String::new, |f| format!("{f} "));
    let rider_line = Line::from(vec![
        Span::styled("▎", theme.official_accent(rider.color)),
        Span::raw(format!("{flag_prefix}{}", rider.rider_name)),
    ]);
    let status_cell = if rider.on_pit {
        Cell::from(Span::styled(
            locale.t(TextKey::BadgePit),
            theme.warning_badge(),
        ))
    } else {
        Cell::from(rider.status.as_deref().unwrap_or("-"))
    };

    Row::new([
        Cell::from(pos),
        Cell::from(Line::from(num_badge)),
        Cell::from(rider_line),
        Cell::from(
            rider
                .team_name
                .as_deref()
                .or(rider.bike_name.as_deref())
                .unwrap_or("-"),
        ),
        Cell::from(rider.best_lap.as_deref().unwrap_or("-")),
        Cell::from(rider.gap_first.as_deref().unwrap_or("-")),
        Cell::from(rider.laps.map_or_else(|| "-".to_owned(), |l| l.to_string())),
        status_cell,
    ])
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
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(inner);

    let (asset_url, circuit_caption, info_lines) = if let Some(snapshot) = &app.live {
        let idx = app.live_table.selected().unwrap_or(0);
        let mut lines = vec![
            Line::from(Span::styled(
                snapshot.event_name.clone(),
                theme.brand_title(),
            )),
            Line::from(Span::styled(snapshot.circuit_name.clone(), theme.muted())),
        ];
        if let Some(date) = &snapshot.date_formatted {
            lines.push(Line::from(Span::styled(date.clone(), theme.muted())));
        }
        lines.push(Line::default());

        if let Some(rider) = snapshot.riders.get(idx) {
            let badge = Span::styled(
                format!(" #{} ", rider.rider_number),
                theme.official_badge(rider.color),
            );
            lines.push(Line::from(vec![
                badge,
                Span::raw(format!(" {}", rider.rider_name)),
            ]));
            if let Some(team) = &rider.team_name {
                lines.push(Line::from(format!("  {team}")));
            }
            if let Some(bike) = &rider.bike_name {
                lines.push(Line::from(Span::styled(format!("  {bike}"), theme.muted())));
            }
            if let Some(best) = &rider.best_lap {
                lines.push(Line::from(format!("  Best: {best}")));
            }
            if let Some(last) = &rider.last_lap {
                lines.push(Line::from(format!("  Last: {last}")));
            }
            if let Some(gap) = &rider.gap_prev {
                lines.push(Line::from(format!("  Gap prev: {gap}")));
            }
        }
        (
            snapshot.circuit_asset_url.clone(),
            snapshot.circuit_name.clone(),
            lines,
        )
    } else {
        (
            None,
            locale.t(TextKey::TitleLiveTiming).to_owned(),
            vec![Line::from(locale.t(TextKey::MsgNoData))],
        )
    };

    render_image_box(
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
