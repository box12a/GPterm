//! Aligned terminal table renderers featuring official MotoGP TrueColor ANSI styling,
//! country flag emojis, multi-era weekend format indicators, and qualifying cutoff lines.

use std::fmt::Write as _;
use std::io::Write;

use anyhow::Result;
use gpterm_api::SeasonYear;
use gpterm_core::domain::{
    BmwAwardStandings, EventDetail, EventSummary, GroupStandings, LiveTimingSnapshot, RiderProfile,
    RiderStandings, SessionClassification, SpeedKind, TeamProfile,
};
use gpterm_core::{CacheClearReport, CacheStats, GridTarget, LiveSessionState, TextKey};

use crate::output::RenderContext;
use crate::output::ansi::{
    bold, dim, live_state_badge, paint_badge, paint_swatch_label, visible_width,
};
use crate::output::csv_out::format_points;

enum TableLine {
    Row(Vec<String>),
    Divider(String),
}

fn render_table<W: Write>(
    writer: &mut W,
    headers: &[&str],
    lines: &[TableLine],
    right_align_cols: &[usize],
    use_color: bool,
) -> Result<()> {
    let mut widths: Vec<usize> = headers.iter().map(|h| visible_width(h)).collect();
    for line in lines {
        if let TableLine::Row(cells) = line {
            for (idx, cell) in cells.iter().enumerate() {
                if let Some(w) = widths.get_mut(idx) {
                    *w = (*w).max(visible_width(cell));
                }
            }
        }
    }

    let mut header_line = String::new();
    for (idx, h) in headers.iter().enumerate() {
        if idx > 0 {
            header_line.push_str("  ");
        }
        let width = widths.get(idx).copied().unwrap_or(0);
        let pad = width.saturating_sub(visible_width(h));
        if right_align_cols.contains(&idx) {
            header_line.push_str(&" ".repeat(pad));
            header_line.push_str(h);
        } else {
            header_line.push_str(h);
            header_line.push_str(&" ".repeat(pad));
        }
    }
    writeln!(writer, "{}", bold(&header_line, use_color))?;

    let total_width = widths.iter().sum::<usize>() + widths.len().saturating_sub(1) * 2;
    writeln!(writer, "{}", dim(&"─".repeat(total_width), use_color))?;

    for line in lines {
        match line {
            TableLine::Row(cells) => {
                for (idx, cell) in cells.iter().enumerate() {
                    if idx > 0 {
                        write!(writer, "  ")?;
                    }
                    let width = widths.get(idx).copied().unwrap_or(0);
                    let pad = width.saturating_sub(visible_width(cell));
                    if right_align_cols.contains(&idx) {
                        write!(writer, "{}{}", " ".repeat(pad), cell)?;
                    } else {
                        write!(writer, "{}{}", cell, " ".repeat(pad))?;
                    }
                }
                writeln!(writer)?;
            }
            TableLine::Divider(label) => {
                writeln!(writer, "{}", dim(&format!("┄┄┄ {label} ┄┄┄"), use_color))?;
            }
        }
    }

    Ok(())
}

/// Renders Riders World Championship standings as an aligned colored table.
pub fn write_rider_standings_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    data: &RiderStandings,
) -> Result<()> {
    let title = format!(
        "{} — {} ({})",
        ctx.locale.t(TextKey::TitleRidersStandings),
        data.category_name,
        data.season_year
    );
    writeln!(writer, "{}\n", bold(&title, ctx.use_color))?;

    if data.rows.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let headers = [
        ctx.locale.t(TextKey::ColPos),
        ctx.locale.t(TextKey::ColNum),
        ctx.locale.t(TextKey::ColRider),
        ctx.locale.t(TextKey::ColTeam),
        ctx.locale.t(TextKey::ColConstructor),
        ctx.locale.t(TextKey::ColPoints),
        ctx.locale.t(TextKey::ColWins),
        ctx.locale.t(TextKey::ColPodiums),
        ctx.locale.t(TextKey::ColSprintWins),
    ];

    let lines: Vec<TableLine> = data
        .rows
        .iter()
        .map(|row| {
            let num_str = row
                .rider_number
                .map_or_else(|| "-".to_owned(), |n| format!("{n:>2}"));
            let num_badge = paint_badge(&num_str, row.color, ctx.use_color);
            let rider_label = with_flag(&row.rider_name, row.flag_emoji.as_deref());
            TableLine::Row(vec![
                row.position.to_string(),
                num_badge,
                rider_label,
                row.team_name.clone().unwrap_or_else(|| "-".to_owned()),
                row.constructor_name
                    .clone()
                    .unwrap_or_else(|| "-".to_owned()),
                format_points(row.points),
                row.race_wins.to_string(),
                row.podiums.to_string(),
                row.sprint_wins.to_string(),
            ])
        })
        .collect();

    render_table(writer, &headers, &lines, &[0, 5, 6, 7, 8], ctx.use_color)?;
    Ok(())
}

/// Renders BMW M Award qualifying standings as an aligned colored table.
pub fn write_bmw_award_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    data: &BmwAwardStandings,
) -> Result<()> {
    let title = format!(
        "{} ({})",
        ctx.locale.t(TextKey::TitleBmwAward),
        data.season_year
    );
    writeln!(writer, "{}\n", bold(&title, ctx.use_color))?;

    if data.rows.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let headers = [
        ctx.locale.t(TextKey::ColPos),
        ctx.locale.t(TextKey::ColNum),
        ctx.locale.t(TextKey::ColRider),
        ctx.locale.t(TextKey::ColTeam),
        ctx.locale.t(TextKey::ColConstructor),
        ctx.locale.t(TextKey::ColPoints),
    ];

    let lines: Vec<TableLine> = data
        .rows
        .iter()
        .map(|row| {
            let num_str = row
                .rider_number
                .map_or_else(|| "-".to_owned(), |n| format!("{n:>2}"));
            let num_badge = paint_badge(&num_str, row.color, ctx.use_color);
            let rider_label = with_flag(&row.rider_name, row.flag_emoji.as_deref());
            TableLine::Row(vec![
                row.position.to_string(),
                num_badge,
                rider_label,
                row.team_name.clone().unwrap_or_else(|| "-".to_owned()),
                row.constructor_name
                    .clone()
                    .unwrap_or_else(|| "-".to_owned()),
                format_points(row.points),
            ])
        })
        .collect();

    render_table(writer, &headers, &lines, &[0, 5], ctx.use_color)?;
    Ok(())
}

/// Renders Teams or Constructors standings as an aligned colored table.
pub fn write_group_standings_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    title_key: TextKey,
    data: &GroupStandings,
) -> Result<()> {
    let title = format!(
        "{} — {} ({})",
        ctx.locale.t(title_key),
        data.category_name,
        data.season_year
    );
    writeln!(writer, "{}\n", bold(&title, ctx.use_color))?;

    if data.rows.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let headers = [
        ctx.locale.t(TextKey::ColPos),
        ctx.locale.t(TextKey::ColTeam),
        ctx.locale.t(TextKey::ColPoints),
        ctx.locale.t(TextKey::ColWins),
        ctx.locale.t(TextKey::ColSprintWins),
    ];

    let lines: Vec<TableLine> = data
        .rows
        .iter()
        .map(|row| {
            let styled_name = paint_swatch_label(&row.name, row.color, ctx.use_color);
            TableLine::Row(vec![
                row.position.to_string(),
                styled_name,
                format_points(row.points),
                row.race_wins.to_string(),
                row.sprint_wins.to_string(),
            ])
        })
        .collect();

    render_table(writer, &headers, &lines, &[0, 2, 3, 4], ctx.use_color)?;

    if data.is_derived {
        writeln!(
            writer,
            "\n{}",
            dim(ctx.locale.t(TextKey::NoteDerivedStandings), ctx.use_color)
        )?;
    }
    Ok(())
}

/// Renders the season calendar table.
pub fn write_calendar_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    season_year: SeasonYear,
    events: &[EventSummary],
) -> Result<()> {
    let title = format!("{} ({season_year})", ctx.locale.t(TextKey::TitleCalendar));
    writeln!(writer, "{}\n", bold(&title, ctx.use_color))?;

    if events.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let headers = [
        ctx.locale.t(TextKey::ColRound),
        ctx.locale.t(TextKey::ColKind),
        ctx.locale.t(TextKey::ColEvent),
        ctx.locale.t(TextKey::ColCircuit),
        ctx.locale.t(TextKey::ColDates),
        ctx.locale.t(TextKey::ColStatus),
    ];

    let lines: Vec<TableLine> = events
        .iter()
        .map(|ev| {
            let kind = if ev.is_test {
                ctx.locale.t(TextKey::KindTest)
            } else {
                ctx.locale.t(TextKey::KindGrandPrix)
            };
            let dates = match (&ev.date_start, &ev.date_end) {
                (Some(s), Some(e)) => format!("{s} → {e}"),
                (Some(s), None) => s.clone(),
                _ => "-".to_owned(),
            };
            TableLine::Row(vec![
                ev.short_name.clone(),
                kind.to_owned(),
                with_flag(&ev.name, ev.flag_emoji.as_deref()),
                ev.circuit_name.clone(),
                dates,
                ev.status.clone().unwrap_or_else(|| "-".to_owned()),
            ])
        })
        .collect();

    render_table(writer, &headers, &lines, &[], ctx.use_color)?;
    Ok(())
}

/// Renders Grand Prix weekend details, detected format (pre-2023 / 2023–2026 / 2027+), sessions, and starting grid.
pub fn write_event_detail_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    detail: &EventDetail,
) -> Result<()> {
    let heading = format!(
        "{} — {} ({}, {})",
        ctx.locale.t(TextKey::TitleEventDetail),
        with_flag(&detail.event.name, detail.event.flag_emoji.as_deref()),
        detail.category_name,
        detail.season_year
    );
    writeln!(writer, "{}", bold(&heading, ctx.use_color))?;
    writeln!(
        writer,
        "{}",
        dim(
            &format!(
                "{} • {}",
                detail.event.circuit_name,
                ctx.locale.t(detail.weekend_format.label_key())
            ),
            ctx.use_color
        )
    )?;
    writeln!(writer)?;

    let headers = [
        ctx.locale.t(TextKey::ColSession),
        ctx.locale.t(TextKey::ColDates),
        ctx.locale.t(TextKey::ColConditions),
        ctx.locale.t(TextKey::ColStatus),
    ];
    let lines: Vec<TableLine> = detail
        .sessions
        .iter()
        .map(|s| {
            let mut label = s.short_label.clone();
            if let Some(target) = s.grid_target {
                let tag = match target {
                    GridTarget::SprintOnly => " [Sprint Grid]",
                    GridTarget::GrandPrixOnly => " [GP Grid]",
                    GridTarget::UnifiedSprintAndGrandPrix => " [Sprint+GP Grid]",
                };
                label.push_str(tag);
            }
            if let Some(cutoff) = &s.qualifying_cutoff {
                let _ = write!(
                    label,
                    " (Top {} → {})",
                    cutoff.direct_advancers, cutoff.target_phase
                );
            }
            TableLine::Row(vec![
                label,
                s.date.clone().unwrap_or_else(|| "-".to_owned()),
                s.conditions.clone().unwrap_or_else(|| "-".to_owned()),
                s.status.clone().unwrap_or_else(|| "-".to_owned()),
            ])
        })
        .collect();
    render_table(writer, &headers, &lines, &[], ctx.use_color)?;

    if !detail.starting_grid.is_empty() {
        writeln!(
            writer,
            "\n{}\n",
            bold(ctx.locale.t(TextKey::TitleStartingGrid), ctx.use_color)
        )?;
        let grid_headers = [
            ctx.locale.t(TextKey::ColPos),
            ctx.locale.t(TextKey::ColRider),
            ctx.locale.t(TextKey::ColTeam),
            ctx.locale.t(TextKey::ColTime),
        ];
        let grid_lines: Vec<TableLine> = detail
            .starting_grid
            .iter()
            .map(|g| {
                TableLine::Row(vec![
                    g.position.to_string(),
                    paint_swatch_label(
                        &with_flag(&g.rider_name, g.flag_emoji.as_deref()),
                        g.color,
                        ctx.use_color,
                    ),
                    g.team_name.clone().unwrap_or_else(|| "-".to_owned()),
                    g.qualifying_time.clone().unwrap_or_else(|| "-".to_owned()),
                ])
            })
            .collect();
        render_table(writer, &grid_headers, &grid_lines, &[0], ctx.use_color)?;
    }

    Ok(())
}

/// Renders a session classification with optional qualifying cutoff separator line.
pub fn write_session_classification_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    data: &SessionClassification,
) -> Result<()> {
    let title = format!(
        "{} — {} {} ({}, {})",
        ctx.locale.t(TextKey::TitleSessionClassification),
        data.event_name,
        data.session.short_label,
        data.category_name,
        data.season_year
    );
    writeln!(writer, "{}", bold(&title, ctx.use_color))?;
    writeln!(
        writer,
        "{}\n",
        dim(ctx.locale.t(data.weekend_format.label_key()), ctx.use_color)
    )?;

    if data.rows.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let speed_header = match data.speed_kind {
        SpeedKind::Average => ctx.locale.t(TextKey::ColAvgSpeed),
        SpeedKind::Top => ctx.locale.t(TextKey::ColTopSpeed),
    };
    let headers = [
        ctx.locale.t(TextKey::ColPos),
        ctx.locale.t(TextKey::ColNum),
        ctx.locale.t(TextKey::ColRider),
        ctx.locale.t(TextKey::ColTeam),
        ctx.locale.t(TextKey::ColTime),
        ctx.locale.t(TextKey::ColGap),
        ctx.locale.t(TextKey::ColLaps),
        speed_header,
        ctx.locale.t(TextKey::ColPoints),
    ];

    let cutoff = data.session.qualifying_cutoff.as_ref();
    let mut lines = Vec::with_capacity(data.rows.len() + 1);
    let mut cutoff_inserted = false;

    for row in &data.rows {
        if let Some(c) = cutoff
            && !cutoff_inserted
            && row
                .position
                .is_some_and(|p| p > u32::from(c.direct_advancers))
        {
            lines.push(TableLine::Divider(format!(
                "Top {} → {}",
                c.direct_advancers, c.target_phase
            )));
            cutoff_inserted = true;
        }
        let num_str = row
            .rider_number
            .map_or_else(|| "-".to_owned(), |n| format!("{n:>2}"));
        let pos_str = row.position.map_or_else(
            || row.status.clone().unwrap_or_else(|| "NC".to_owned()),
            |p| p.to_string(),
        );
        lines.push(TableLine::Row(vec![
            pos_str,
            paint_badge(&num_str, row.color, ctx.use_color),
            with_flag(&row.rider_name, row.flag_emoji.as_deref()),
            row.team_name.clone().unwrap_or_else(|| "-".to_owned()),
            row.time_or_best_lap
                .clone()
                .unwrap_or_else(|| "-".to_owned()),
            row.gap_first.clone().unwrap_or_else(|| "-".to_owned()),
            row.total_laps
                .map_or_else(|| "-".to_owned(), |l| l.to_string()),
            row.speed_kmh
                .map_or_else(|| "-".to_owned(), |s| format!("{s:.1}")),
            row.points.map_or_else(|| "-".to_owned(), format_points),
        ]));
    }

    render_table(writer, &headers, &lines, &[0, 6, 7, 8], ctx.use_color)?;
    Ok(())
}

/// Renders a live timing snapshot with official rider colors, flags, and LIVE/PIT badges.
pub fn write_live_timing_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    snap: &LiveTimingSnapshot,
) -> Result<()> {
    let state = snap.session_state();
    let status_text = match state {
        LiveSessionState::Live => ctx.locale.t(TextKey::BadgeLive),
        LiveSessionState::RedFlag => ctx.locale.t(TextKey::BadgeRedFlag),
        LiveSessionState::Interrupted => ctx.locale.t(TextKey::BadgeInterrupted),
        LiveSessionState::Delayed => ctx.locale.t(TextKey::BadgeDelayed),
        LiveSessionState::Finished => ctx.locale.t(TextKey::BadgeFinished),
    };
    let badge = live_state_badge(status_text, state, ctx.use_color);
    let title = format!(
        "{badge} {} — {} {} ({})",
        ctx.locale.t(TextKey::TitleLiveTiming),
        with_flag(&snap.event_name, snap.flag_emoji.as_deref()),
        snap.session_shortname,
        snap.category
    );
    writeln!(writer, "{}", bold(&title, ctx.use_color))?;
    writeln!(
        writer,
        "{}\n",
        dim(
            &format!(
                "{} • {}",
                snap.circuit_name,
                snap.date_formatted.as_deref().unwrap_or("-")
            ),
            ctx.use_color
        )
    )?;

    if snap.riders.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let headers = [
        ctx.locale.t(TextKey::ColPos),
        ctx.locale.t(TextKey::ColNum),
        ctx.locale.t(TextKey::ColRider),
        ctx.locale.t(TextKey::ColTeam),
        ctx.locale.t(TextKey::ColTime),
        ctx.locale.t(TextKey::ColGap),
        ctx.locale.t(TextKey::ColLaps),
        ctx.locale.t(TextKey::ColStatus),
    ];

    let pit_label = ctx.locale.t(TextKey::BadgePit);
    let lines: Vec<TableLine> = snap
        .riders
        .iter()
        .map(|row| {
            let num_padded = format!("{:>2}", row.rider_number);
            let status = if row.on_pit {
                pit_label.to_owned()
            } else {
                row.status.clone().unwrap_or_else(|| "-".to_owned())
            };
            TableLine::Row(vec![
                row.position.map_or_else(
                    || row.status.clone().unwrap_or_else(|| "NC".to_owned()),
                    |p| p.to_string(),
                ),
                paint_badge(&num_padded, row.color, ctx.use_color),
                with_flag(&row.rider_name, row.flag_emoji.as_deref()),
                row.team_name.clone().unwrap_or_else(|| "-".to_owned()),
                row.best_lap.clone().unwrap_or_else(|| "-".to_owned()),
                row.gap_first.clone().unwrap_or_else(|| "-".to_owned()),
                row.laps.map_or_else(|| "-".to_owned(), |l| l.to_string()),
                status,
            ])
        })
        .collect();

    render_table(writer, &headers, &lines, &[0, 6], ctx.use_color)?;
    Ok(())
}

/// Renders official riders roster table.
pub fn write_riders_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    season_year: SeasonYear,
    riders: &[RiderProfile],
) -> Result<()> {
    let title = format!("{} ({season_year})", ctx.locale.t(TextKey::TitleRiders));
    writeln!(writer, "{}\n", bold(&title, ctx.use_color))?;

    if riders.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let headers = [
        ctx.locale.t(TextKey::ColNum),
        ctx.locale.t(TextKey::ColRider),
        ctx.locale.t(TextKey::ColNation),
        ctx.locale.t(TextKey::ColTeam),
        ctx.locale.t(TextKey::ColConstructor),
    ];
    let lines: Vec<TableLine> = riders
        .iter()
        .map(|r| {
            let num = r
                .number
                .map_or_else(|| "-".to_owned(), |n| format!("{n:>2}"));
            TableLine::Row(vec![
                paint_badge(&num, r.color, ctx.use_color),
                r.full_name.clone(),
                with_flag(
                    r.country_iso.as_deref().unwrap_or("-"),
                    r.flag_emoji.as_deref(),
                ),
                r.team_name.clone().unwrap_or_else(|| "-".to_owned()),
                r.constructor_name.clone().unwrap_or_else(|| "-".to_owned()),
            ])
        })
        .collect();
    render_table(writer, &headers, &lines, &[], ctx.use_color)?;
    Ok(())
}

/// Renders official teams roster with MotoGP hex color swatches.
pub fn write_teams_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    season_year: SeasonYear,
    category_name: &str,
    teams: &[TeamProfile],
) -> Result<()> {
    let title = format!(
        "{} — {category_name} ({season_year})",
        ctx.locale.t(TextKey::TitleTeams)
    );
    writeln!(writer, "{}\n", bold(&title, ctx.use_color))?;

    if teams.is_empty() {
        writeln!(writer, "{}", ctx.locale.t(TextKey::MsgNoData))?;
        return Ok(());
    }

    let headers = [
        ctx.locale.t(TextKey::ColTeam),
        ctx.locale.t(TextKey::ColConstructor),
        ctx.locale.t(TextKey::ColColor),
        ctx.locale.t(TextKey::ColRiders),
    ];
    let lines: Vec<TableLine> = teams
        .iter()
        .map(|t| {
            let color_hex = t
                .color
                .map_or_else(|| "-".to_owned(), |c| c.background.to_hex());
            TableLine::Row(vec![
                paint_swatch_label(&t.name, t.color, ctx.use_color),
                t.constructor_name.clone().unwrap_or_else(|| "-".to_owned()),
                color_hex,
                t.rider_names.join(", "),
            ])
        })
        .collect();
    render_table(writer, &headers, &lines, &[], ctx.use_color)?;
    Ok(())
}

/// Renders disk cache summary stats.
pub fn write_cache_stats_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    stats: &CacheStats,
) -> Result<()> {
    writeln!(
        writer,
        "{}\n",
        bold(ctx.locale.t(TextKey::TitleCacheInfo), ctx.use_color)
    )?;
    writeln!(writer, "Path:    {}", stats.root_dir.display())?;
    writeln!(writer, "Entries: {}", stats.entry_count)?;
    writeln!(writer, "Bytes:   {}", stats.total_bytes)?;
    Ok(())
}

/// Renders cache clear confirmation report.
pub fn write_cache_clear_table<W: Write>(
    writer: &mut W,
    ctx: RenderContext,
    report: &CacheClearReport,
) -> Result<()> {
    writeln!(
        writer,
        "{} ({} entries, {} bytes freed from {})",
        ctx.locale.t(TextKey::MsgCacheCleared),
        report.removed_entries,
        report.freed_bytes,
        report.root_dir.display()
    )?;
    Ok(())
}

fn with_flag(label: &str, flag: Option<&str>) -> String {
    match flag {
        Some(emoji) => format!("{emoji} {label}"),
        None => label.to_owned(),
    }
}
