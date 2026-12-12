//! RFC 4180 CSV export formatters for `--format csv`.

use std::io::Write;

use anyhow::Result;
use gpterm_core::domain::{
    BmwAwardStandings, EventDetail, EventSummary, GroupStandings, LiveTimingSnapshot, RiderProfile,
    RiderStandings, SessionClassification, TeamProfile,
};
use gpterm_core::{CacheClearReport, CacheStats};

/// Exports Riders World Championship standings as CSV.
pub fn write_rider_standings_csv<W: Write>(writer: &mut W, data: &RiderStandings) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "position",
        "number",
        "rider",
        "country",
        "team",
        "constructor",
        "points",
        "race_wins",
        "podiums",
        "sprint_wins",
        "color_hex",
    ])?;
    for row in &data.rows {
        csv_writer.write_record([
            row.position.to_string(),
            row.rider_number.map_or_else(String::new, |n| n.to_string()),
            row.rider_name.clone(),
            row.country_iso.clone().unwrap_or_default(),
            row.team_name.clone().unwrap_or_default(),
            row.constructor_name.clone().unwrap_or_default(),
            format_points(row.points),
            row.race_wins.to_string(),
            row.podiums.to_string(),
            row.sprint_wins.to_string(),
            row.color
                .map_or_else(String::new, |c| c.background.to_hex()),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports BMW M Award qualifying standings as CSV.
pub fn write_bmw_award_csv<W: Write>(writer: &mut W, data: &BmwAwardStandings) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "position",
        "number",
        "rider",
        "country",
        "team",
        "constructor",
        "points",
        "color_hex",
    ])?;
    for row in &data.rows {
        csv_writer.write_record([
            row.position.to_string(),
            row.rider_number.map_or_else(String::new, |n| n.to_string()),
            row.rider_name.clone(),
            row.country_iso.clone().unwrap_or_default(),
            row.team_name.clone().unwrap_or_default(),
            row.constructor_name.clone().unwrap_or_default(),
            format_points(row.points),
            row.color
                .map_or_else(String::new, |c| c.background.to_hex()),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports Teams or Constructors standings as CSV.
pub fn write_group_standings_csv<W: Write>(writer: &mut W, data: &GroupStandings) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "position",
        "name",
        "subtitle",
        "points",
        "race_wins",
        "sprint_wins",
        "is_derived",
        "color_hex",
    ])?;
    for row in &data.rows {
        csv_writer.write_record([
            row.position.to_string(),
            row.name.clone(),
            row.subtitle.clone().unwrap_or_default(),
            format_points(row.points),
            row.race_wins.to_string(),
            row.sprint_wins.to_string(),
            data.is_derived.to_string(),
            row.color
                .map_or_else(String::new, |c| c.background.to_hex()),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports season calendar events as CSV.
pub fn write_calendar_csv<W: Write>(writer: &mut W, events: &[EventSummary]) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "short_name",
        "name",
        "circuit",
        "country",
        "date_start",
        "date_end",
        "is_test",
        "status",
    ])?;
    for ev in events {
        csv_writer.write_record([
            ev.short_name.clone(),
            ev.name.clone(),
            ev.circuit_name.clone(),
            ev.country_name.clone(),
            ev.date_start.clone().unwrap_or_default(),
            ev.date_end.clone().unwrap_or_default(),
            ev.is_test.to_string(),
            ev.status.clone().unwrap_or_default(),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports weekend sessions for an event as CSV.
pub fn write_event_detail_csv<W: Write>(writer: &mut W, detail: &EventDetail) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record(["session", "kind", "status", "date", "conditions"])?;
    for s in &detail.sessions {
        csv_writer.write_record([
            s.short_label.clone(),
            format!("{:?}", s.kind),
            s.status.clone().unwrap_or_default(),
            s.date.clone().unwrap_or_default(),
            s.conditions.clone().unwrap_or_default(),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports a session classification as CSV.
pub fn write_session_classification_csv<W: Write>(
    writer: &mut W,
    data: &SessionClassification,
) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "position",
        "number",
        "rider",
        "country",
        "team",
        "constructor",
        "time_or_best_lap",
        "gap_first",
        "laps",
        "speed_kmh",
        "points",
        "status",
    ])?;
    for row in &data.rows {
        csv_writer.write_record([
            row.position.map_or_else(String::new, |p| p.to_string()),
            row.rider_number.map_or_else(String::new, |n| n.to_string()),
            row.rider_name.clone(),
            row.country_iso.clone().unwrap_or_default(),
            row.team_name.clone().unwrap_or_default(),
            row.constructor_name.clone().unwrap_or_default(),
            row.time_or_best_lap.clone().unwrap_or_default(),
            row.gap_first.clone().unwrap_or_default(),
            row.total_laps.map_or_else(String::new, |l| l.to_string()),
            row.speed_kmh
                .map_or_else(String::new, |s| format!("{s:.1}")),
            row.points.map_or_else(String::new, format_points),
            row.status.clone().unwrap_or_default(),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports a live timing snapshot as CSV.
pub fn write_live_timing_csv<W: Write>(writer: &mut W, snap: &LiveTimingSnapshot) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "position",
        "number",
        "rider",
        "nation",
        "team",
        "bike",
        "best_lap",
        "last_lap",
        "laps",
        "gap_first",
        "on_pit",
        "status",
    ])?;
    for row in &snap.riders {
        csv_writer.write_record([
            row.position.map_or_else(String::new, |p| p.to_string()),
            row.rider_number.clone(),
            row.rider_name.clone(),
            row.nation.clone().unwrap_or_default(),
            row.team_name.clone().unwrap_or_default(),
            row.bike_name.clone().unwrap_or_default(),
            row.best_lap.clone().unwrap_or_default(),
            row.last_lap.clone().unwrap_or_default(),
            row.laps.map_or_else(String::new, |l| l.to_string()),
            row.gap_first.clone().unwrap_or_default(),
            row.on_pit.to_string(),
            row.status.clone().unwrap_or_default(),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports official riders roster as CSV.
pub fn write_riders_csv<W: Write>(writer: &mut W, riders: &[RiderProfile]) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record([
        "number",
        "rider",
        "country",
        "category",
        "team",
        "constructor",
        "color_hex",
    ])?;
    for r in riders {
        csv_writer.write_record([
            r.number.map_or_else(String::new, |n| n.to_string()),
            r.full_name.clone(),
            r.country_iso.clone().unwrap_or_default(),
            r.category_name.clone().unwrap_or_default(),
            r.team_name.clone().unwrap_or_default(),
            r.constructor_name.clone().unwrap_or_default(),
            r.color.map_or_else(String::new, |c| c.background.to_hex()),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports official teams roster as CSV.
pub fn write_teams_csv<W: Write>(writer: &mut W, teams: &[TeamProfile]) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record(["team", "constructor", "type", "color_hex", "riders"])?;
    for t in teams {
        csv_writer.write_record([
            t.name.clone(),
            t.constructor_name.clone().unwrap_or_default(),
            t.team_type.clone().unwrap_or_default(),
            t.color.map_or_else(String::new, |c| c.background.to_hex()),
            t.rider_names.join("; "),
        ])?;
    }
    csv_writer.flush()?;
    Ok(())
}

/// Exports cache stats as CSV.
pub fn write_cache_stats_csv<W: Write>(writer: &mut W, stats: &CacheStats) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record(["root_dir", "entry_count", "total_bytes"])?;
    csv_writer.write_record([
        stats.root_dir.display().to_string(),
        stats.entry_count.to_string(),
        stats.total_bytes.to_string(),
    ])?;
    csv_writer.flush()?;
    Ok(())
}

/// Exports cache clear report as CSV.
pub fn write_cache_clear_csv<W: Write>(writer: &mut W, report: &CacheClearReport) -> Result<()> {
    let mut csv_writer = csv::Writer::from_writer(writer);
    csv_writer.write_record(["root_dir", "removed_entries", "freed_bytes"])?;
    csv_writer.write_record([
        report.root_dir.display().to_string(),
        report.removed_entries.to_string(),
        report.freed_bytes.to_string(),
    ])?;
    csv_writer.flush()?;
    Ok(())
}

pub(crate) fn format_points(points: f64) -> String {
    if (points.fract()).abs() < f64::EPSILON {
        format!("{points:.0}")
    } else {
        format!("{points:.1}")
    }
}
