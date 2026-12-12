//! CLI command execution dispatcher connecting [`Cli`] to [`MotoGpService`] and stdout formatters.

use std::io::Write;

use anyhow::Result;
use gpterm_api::{MotoGpClient, SeasonYear};
use gpterm_core::{AppConfig, MotoGpService, OutputFormat, Route, StandingsKind, TextKey};
use gpterm_tui::TuiOptions;

use crate::cli::{CacheCommand, Cli, Command};
use crate::output::RenderContext;
use crate::output::{csv_out, json_out, table};

/// Builds [`TuiOptions`] from parsed [`Cli`] flags and [`AppConfig`] for default TUI deep-linking.
pub fn build_tui_options(cli: &Cli, config: &AppConfig, is_stdout_tty: bool) -> TuiOptions {
    TuiOptions {
        locale: config.resolve_locale(cli.lang),
        default_category: config.default_category.clone(),
        poll_interval_ms: config.live_poll_interval_ms,
        show_images: !cli.no_images && config.show_images,
        use_colors: cli.use_ansi_colors(is_stdout_tty, config.enable_colors),
        emoji_flags: !cli.ascii_flags && config.emoji_flags,
        enable_mouse: !cli.no_mouse,
        dev_mode: cli.dev_mode,
        initial_route: cli.to_route().unwrap_or(Route::Dashboard),
    }
}

/// Executes a parsed [`Cli`] invocation in stdout mode against `service`, writing formatted
/// output to `stdout` and optional diagnostic notices to `stderr`.
pub async fn run_cli<C, WOut, WErr>(
    cli: &Cli,
    config: &AppConfig,
    service: &MotoGpService<C>,
    is_stdout_tty: bool,
    stdout: &mut WOut,
    stderr: &mut WErr,
) -> Result<()>
where
    C: MotoGpClient,
    WOut: Write,
    WErr: Write,
{
    let locale = config.resolve_locale(cli.lang);
    let format = cli.output_format();
    let use_color = cli.use_ansi_colors(is_stdout_tty, config.enable_colors);
    let ctx = RenderContext {
        locale,
        format,
        use_color,
    };

    if let Some(Command::Cache { action }) = &cli.command {
        return run_cache_command(*action, service, ctx, stdout);
    }

    let route = cli.to_route().unwrap_or(Route::Dashboard);
    let res = execute_route(&route, config, service, ctx, stdout).await;
    if cli.dev_mode {
        write_dev_traces_stderr(stderr, service.tracer().snapshot().as_slice())?;
    }
    res
}

fn write_dev_traces_stderr<W: Write>(
    stderr: &mut W,
    traces: &[gpterm_core::RequestTrace],
) -> Result<()> {
    writeln!(stderr, "[dev] Requests recorded: {}", traces.len())?;
    for tr in traces {
        if let Some(detail) = &tr.detail {
            writeln!(
                stderr,
                "[dev] {} {:<10} {:>5}ms  {} {} ({detail})",
                tr.timestamp,
                format!("[{}]", tr.status_label),
                tr.duration_ms,
                tr.method,
                tr.endpoint
            )?;
        } else {
            writeln!(
                stderr,
                "[dev] {} {:<10} {:>5}ms  {} {}",
                tr.timestamp,
                format!("[{}]", tr.status_label),
                tr.duration_ms,
                tr.method,
                tr.endpoint
            )?;
        }
    }
    Ok(())
}

fn run_cache_command<C: MotoGpClient, W: Write>(
    action: CacheCommand,
    service: &MotoGpService<C>,
    ctx: RenderContext,
    stdout: &mut W,
) -> Result<()> {
    match action {
        CacheCommand::Info => {
            let stats = service.cache().info()?;
            match ctx.format {
                OutputFormat::Table => table::write_cache_stats_table(stdout, ctx, &stats),
                OutputFormat::Json => json_out::write_json(stdout, &stats),
                OutputFormat::Csv => csv_out::write_cache_stats_csv(stdout, &stats),
            }
        }
        CacheCommand::Clear => {
            let report = service.cache().clear()?;
            match ctx.format {
                OutputFormat::Table => table::write_cache_clear_table(stdout, ctx, &report),
                OutputFormat::Json => json_out::write_json(stdout, &report),
                OutputFormat::Csv => csv_out::write_cache_clear_csv(stdout, &report),
            }
        }
    }
}

async fn execute_route<C: MotoGpClient, W: Write>(
    route: &Route,
    config: &AppConfig,
    service: &MotoGpService<C>,
    ctx: RenderContext,
    stdout: &mut W,
) -> Result<()> {
    match route {
        Route::Dashboard | Route::LiveTiming { .. } => {
            let snapshot = service.live_timing().await?;
            match ctx.format {
                OutputFormat::Table => table::write_live_timing_table(stdout, ctx, &snapshot),
                OutputFormat::Json => json_out::write_json(stdout, &snapshot),
                OutputFormat::Csv => csv_out::write_live_timing_csv(stdout, &snapshot),
            }
        }
        Route::Standings {
            kind,
            season,
            category,
        } => {
            let cat = category
                .as_deref()
                .or(Some(config.default_category.as_str()));
            execute_standings(*kind, *season, cat, service, ctx, stdout).await
        }
        Route::Calendar {
            season,
            include_tests,
        } => {
            let (resolved_season, events) = service.calendar(*season, *include_tests).await?;
            match ctx.format {
                OutputFormat::Table => {
                    table::write_calendar_table(stdout, ctx, resolved_season.year, &events)
                }
                OutputFormat::Json => json_out::write_json(stdout, &events),
                OutputFormat::Csv => csv_out::write_calendar_csv(stdout, &events),
            }
        }
        Route::EventDetail {
            event_query,
            season,
            category,
        } => {
            let cat = category
                .as_deref()
                .or(Some(config.default_category.as_str()));
            let detail = service
                .event_detail(event_query.as_deref(), *season, cat)
                .await?;
            match ctx.format {
                OutputFormat::Table => table::write_event_detail_table(stdout, ctx, &detail),
                OutputFormat::Json => json_out::write_json(stdout, &detail),
                OutputFormat::Csv => csv_out::write_event_detail_csv(stdout, &detail),
            }
        }
        Route::SessionClassification {
            session_query,
            event_query,
            season,
            category,
        } => {
            let cat = category
                .as_deref()
                .or(Some(config.default_category.as_str()));
            let cls = service
                .session_classification(session_query, event_query.as_deref(), *season, cat)
                .await?;
            match ctx.format {
                OutputFormat::Table => table::write_session_classification_table(stdout, ctx, &cls),
                OutputFormat::Json => json_out::write_json(stdout, &cls),
                OutputFormat::Csv => csv_out::write_session_classification_csv(stdout, &cls),
            }
        }
        Route::Riders { season, category } => {
            let (year, riders) = service.riders(*season, category.as_deref()).await?;
            match ctx.format {
                OutputFormat::Table => table::write_riders_table(stdout, ctx, year, &riders),
                OutputFormat::Json => json_out::write_json(stdout, &riders),
                OutputFormat::Csv => csv_out::write_riders_csv(stdout, &riders),
            }
        }
        Route::Teams { season, category } => {
            let cat = category
                .as_deref()
                .or(Some(config.default_category.as_str()));
            let (year, cat_name, teams) = service.teams(*season, cat).await?;
            match ctx.format {
                OutputFormat::Table => {
                    table::write_teams_table(stdout, ctx, year, &cat_name, &teams)
                }
                OutputFormat::Json => json_out::write_json(stdout, &teams),
                OutputFormat::Csv => csv_out::write_teams_csv(stdout, &teams),
            }
        }
        Route::Replay { path } => {
            anyhow::bail!(
                "local session replay ('{}') will be available in Milestone 4",
                path.display()
            );
        }
    }
}

async fn execute_standings<C: MotoGpClient, W: Write>(
    kind: StandingsKind,
    season: Option<SeasonYear>,
    category: Option<&str>,
    service: &MotoGpService<C>,
    ctx: RenderContext,
    stdout: &mut W,
) -> Result<()> {
    match kind {
        StandingsKind::Riders => {
            let data = service.rider_standings(season, category).await?;
            match ctx.format {
                OutputFormat::Table => table::write_rider_standings_table(stdout, ctx, &data),
                OutputFormat::Json => json_out::write_json(stdout, &data),
                OutputFormat::Csv => csv_out::write_rider_standings_csv(stdout, &data),
            }
        }
        StandingsKind::BmwAward => {
            let data = service.bmw_award_standings(season).await?;
            match ctx.format {
                OutputFormat::Table => table::write_bmw_award_table(stdout, ctx, &data),
                OutputFormat::Json => json_out::write_json(stdout, &data),
                OutputFormat::Csv => csv_out::write_bmw_award_csv(stdout, &data),
            }
        }
        StandingsKind::Teams => {
            let data = service.team_standings(season, category).await?;
            match ctx.format {
                OutputFormat::Table => table::write_group_standings_table(
                    stdout,
                    ctx,
                    TextKey::TitleTeamsStandings,
                    &data,
                ),
                OutputFormat::Json => json_out::write_json(stdout, &data),
                OutputFormat::Csv => csv_out::write_group_standings_csv(stdout, &data),
            }
        }
        StandingsKind::Constructors => {
            let data = service.constructor_standings(season, category).await?;
            match ctx.format {
                OutputFormat::Table => table::write_group_standings_table(
                    stdout,
                    ctx,
                    TextKey::TitleConstructorsStandings,
                    &data,
                ),
                OutputFormat::Json => json_out::write_json(stdout, &data),
                OutputFormat::Csv => csv_out::write_group_standings_csv(stdout, &data),
            }
        }
    }
}
