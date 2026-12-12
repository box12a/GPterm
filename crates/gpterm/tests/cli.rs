//! Integration tests for `gpterm` CLI parsing, deep-link `Route` mapping,
//! TrueColor ANSI table / JSON / CSV stdout formatting, i18n (`en`/`fr`), and disk cache commands.

use std::time::Duration;

use clap::Parser;
use gpterm::{Cli, build_tui_options, run_cli};
use gpterm_api::{ApiResult, ClientConfig, MotoGpHttpClient, SeasonYear};
use gpterm_core::{
    AppConfig, DiskCache, Locale, MotoGpService, OutputFormat, Route, StandingsKind,
};
use tempfile::TempDir;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn mount_fixture(server: &MockServer, route: &str, body: &str) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/json"))
        .mount(server)
        .await;
}

async fn setup_mock_server() -> MockServer {
    let server = MockServer::start().await;
    mount_fixture(
        &server,
        "/results/seasons",
        include_str!("../../gpterm-api/tests/fixtures/results_seasons.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/results/categories",
        include_str!("../../gpterm-api/tests/fixtures/results_categories_2025.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/results/events",
        include_str!("../../gpterm-api/tests/fixtures/results_events_2025.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/results/sessions",
        include_str!("../../gpterm-api/tests/fixtures/results_sessions_2025_tha.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/results/session/8a982e72-625e-440f-aad8-5bd8801944ad/classification",
        include_str!("../../gpterm-api/tests/fixtures/results_classification_race_2025.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/results/event/b84b9bd0-3ef3-4367-90cb-2840350673ca/category/e8c110ad-64aa-4e8e-8a86-f2f152f6a942/grid",
        include_str!("../../gpterm-api/tests/fixtures/results_event_grid_2025.json"),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/v2/results/world-standings"))
        .and(query_param("type", "rider"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!(
                "../../gpterm-api/tests/fixtures/results_v2_world_standings_riders_2026.json"
            ),
            "application/json",
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/results/world-standings"))
        .and(query_param("type", "constructor"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!(
                "../../gpterm-api/tests/fixtures/results_v2_world_standings_constructors_2026.json"
            ),
            "application/json",
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v2/results/world-standings"))
        .and(query_param("type", "team"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!(
                "../../gpterm-api/tests/fixtures/results_v2_world_standings_teams_2026.json"
            ),
            "application/json",
        ))
        .mount(&server)
        .await;
    mount_fixture(
        &server,
        "/results/standings/bmwaward",
        include_str!("../../gpterm-api/tests/fixtures/results_standings_bmwaward_2025.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/timing-gateway/livetiming-lite",
        include_str!("../../gpterm-api/tests/fixtures/live_timing_lite_2027_test.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/teams",
        include_str!("../../gpterm-api/tests/fixtures/broadcast_teams_motogp_2025.json"),
    )
    .await;
    mount_fixture(
        &server,
        "/riders",
        include_str!("../../gpterm-api/tests/fixtures/broadcast_riders_2025.json"),
    )
    .await;
    server
}

fn mock_service(
    server: &MockServer,
    temp: &TempDir,
    cli: &Cli,
) -> ApiResult<MotoGpService<MotoGpHttpClient>> {
    let client_cfg = ClientConfig::with_base_url(server.uri())
        .with_max_retries(0)
        .with_request_timeout(Duration::from_secs(5));
    let client = MotoGpHttpClient::new(client_cfg)?;
    let cache = DiskCache::with_root(temp.path().join("cache"));
    Ok(MotoGpService::new(client, cache, cli.cache_policy()))
}

#[test]
fn parses_cli_subcommands_into_deep_link_routes() {
    let bmw = Cli::parse_from(["gpterm", "standings", "bmw", "--season", "2025"]);
    assert_eq!(
        bmw.to_route(),
        Some(Route::Standings {
            kind: StandingsKind::BmwAward,
            season: Some(SeasonYear::new(2025)),
            category: None,
        })
    );
    assert!(!bmw.is_explicit_cli_mode(true));
    assert!(bmw.is_explicit_cli_mode(false));

    let session = Cli::parse_from([
        "gpterm", "session", "Q2", "--event", "THA", "--season", "2025", "--json",
    ]);
    assert_eq!(session.output_format(), OutputFormat::Json);
    assert!(session.is_explicit_cli_mode(true));
    assert_eq!(
        session.to_route(),
        Some(Route::SessionClassification {
            session_query: "Q2".to_owned(),
            event_query: Some("THA".to_owned()),
            season: Some(SeasonYear::new(2025)),
            category: None,
        })
    );

    let default_event = Cli::parse_from(["gpterm", "event"]);
    assert_eq!(
        default_event.to_route(),
        Some(Route::EventDetail {
            event_query: None,
            season: None,
            category: None,
        })
    );

    let default_session = Cli::parse_from(["gpterm", "session", "FP1"]);
    assert_eq!(
        default_session.to_route(),
        Some(Route::SessionClassification {
            session_query: "FP1".to_owned(),
            event_query: None,
            season: None,
            category: None,
        })
    );

    let cache_cmd = Cli::parse_from(["gpterm", "cache", "info"]);
    assert!(cache_cmd.to_route().is_none());
    assert!(cache_cmd.is_explicit_cli_mode(true));
}

#[tokio::test]
async fn renders_bmw_award_in_table_json_and_csv_with_en_and_fr() {
    let server = setup_mock_server().await;
    let temp = TempDir::new().expect("tempdir");
    let config = AppConfig::default();

    // 1. Table mode with French localization and no ANSI color
    let cli_fr = Cli::parse_from([
        "gpterm",
        "standings",
        "bmw",
        "--season",
        "2025",
        "--cli",
        "--lang",
        "fr",
        "--no-color",
    ]);
    let service = mock_service(&server, &temp, &cli_fr).expect("mock service");
    let mut out = Vec::new();
    let mut err = Vec::new();
    run_cli(&cli_fr, &config, &service, true, &mut out, &mut err)
        .await
        .expect("bmw table fr");
    let stdout_str = String::from_utf8(out).expect("utf8 stdout");
    assert!(err.is_empty());
    assert!(stdout_str.contains("BMW M Award — Classement Qualifications (2025)"));
    assert!(stdout_str.contains("Marc Marquez"));
    assert!(stdout_str.contains("351"));
    assert!(!stdout_str.contains("\x1b["));

    // 2. JSON mode (machine-readable)
    let cli_json = Cli::parse_from(["gpterm", "standings", "bmw", "--season", "2025", "--json"]);
    let mut out_json = Vec::new();
    let mut err_json = Vec::new();
    run_cli(
        &cli_json,
        &config,
        &service,
        true,
        &mut out_json,
        &mut err_json,
    )
    .await
    .expect("bmw json");
    let parsed: serde_json::Value = serde_json::from_slice(&out_json).expect("valid JSON output");
    assert_eq!(parsed["season_year"], 2025);
    assert_eq!(parsed["rows"][0]["points"], 351.0);

    // 3. CSV mode
    let cli_csv = Cli::parse_from([
        "gpterm",
        "standings",
        "bmw",
        "--season",
        "2025",
        "--format",
        "csv",
    ]);
    let mut out_csv = Vec::new();
    let mut err_csv = Vec::new();
    run_cli(
        &cli_csv,
        &config,
        &service,
        false,
        &mut out_csv,
        &mut err_csv,
    )
    .await
    .expect("bmw csv");
    let csv_str = String::from_utf8(out_csv).expect("utf8 csv");
    assert!(csv_str.starts_with("position,number,rider,country,team,constructor,points,color_hex"));
    assert!(csv_str.contains("Marc Marquez"));
}

#[test]
fn builds_tui_deep_link_options_from_cli_subcommands() {
    let config = AppConfig::default();

    let bmw = Cli::parse_from([
        "gpterm",
        "standings",
        "bmw",
        "--season",
        "2025",
        "--lang",
        "fr",
        "--no-images",
        "--no-color",
        "--ascii-flags",
        "--no-mouse",
        "--dev",
    ]);
    assert!(!bmw.is_explicit_cli_mode(true));
    let opts = build_tui_options(&bmw, &config, true);
    assert_eq!(opts.locale, Locale::Fr);
    assert!(!opts.show_images);
    assert!(!opts.use_colors);
    assert!(!opts.emoji_flags);
    assert!(!opts.enable_mouse);
    assert!(opts.dev_mode);
    assert_eq!(
        opts.initial_route,
        Route::Standings {
            kind: StandingsKind::BmwAward,
            season: Some(SeasonYear::new(2025)),
            category: None,
        }
    );

    let default_root = Cli::parse_from(["gpterm"]);
    assert!(!default_root.is_explicit_cli_mode(true));
    let root_opts = build_tui_options(&default_root, &config, true);
    assert!(root_opts.enable_mouse);
    assert_eq!(root_opts.initial_route, Route::Dashboard);
    assert!(root_opts.show_images);
    assert!(root_opts.emoji_flags);
    assert!(!root_opts.dev_mode);
}

#[tokio::test]
async fn renders_live_timing_with_official_truecolor_ansi() {
    let server = setup_mock_server().await;
    let temp = TempDir::new().expect("tempdir");
    let config = AppConfig::default();

    // Explicit `--cli` on a TTY renders colored table to stdout with zero stderr notices
    let cli = Cli::parse_from(["gpterm", "live", "--cli", "--lang", "en"]);
    let service = mock_service(&server, &temp, &cli).expect("mock service");
    let mut out = Vec::new();
    let mut err = Vec::new();
    run_cli(&cli, &config, &service, true, &mut out, &mut err)
        .await
        .expect("live timing");

    let stdout_str = String::from_utf8(out).expect("utf8 stdout");
    assert!(err.is_empty());
    assert!(stdout_str.contains("VALENCIA TEST"));
    assert!(stdout_str.contains("Fabio QUARTARARO"));
    assert!(stdout_str.contains("Pol ESPARGARO"));
    assert!(stdout_str.contains("NC"));
    // Official Honda HRC red (#e50000 -> RGB 229,0,0) emitted in ANSI TrueColor when TTY colors enabled
    if std::env::var_os("NO_COLOR").is_none() {
        assert!(stdout_str.contains("\x1b[48;2;229;0;0;"));
    }
}

#[tokio::test]
async fn renders_event_weekend_format_teams_standings_and_cache_commands() {
    let server = setup_mock_server().await;
    let temp = TempDir::new().expect("tempdir");
    let config = AppConfig::default();

    // Event detail without explicit event name selects latest event automatically
    let cli_ev_default = Cli::parse_from([
        "gpterm",
        "event",
        "--season",
        "2025",
        "--cli",
        "--no-color",
        "--lang",
        "en",
    ]);
    let service = mock_service(&server, &temp, &cli_ev_default).expect("mock service");
    let mut out_ev_default = Vec::new();
    run_cli(
        &cli_ev_default,
        &config,
        &service,
        true,
        &mut out_ev_default,
        &mut Vec::new(),
    )
    .await
    .expect("default latest event detail");
    let ev_default_str = String::from_utf8(out_ev_default).expect("utf8");
    assert!(ev_default_str.contains("Grand Prix Weekend"));

    // Event detail shows detected 2023-2026 format and starting grid
    let cli_ev = Cli::parse_from([
        "gpterm",
        "event",
        "THA",
        "--season",
        "2025",
        "--cli",
        "--no-color",
        "--lang",
        "en",
    ]);
    let mut out_ev = Vec::new();
    run_cli(
        &cli_ev,
        &config,
        &service,
        true,
        &mut out_ev,
        &mut Vec::new(),
    )
    .await
    .expect("event detail");
    let ev_str = String::from_utf8(out_ev).expect("utf8");
    assert!(ev_str.contains("2023–2026 Sprint Format") && ev_str.contains("Starting Grid"));

    // Cache info & clear
    let cli_info = Cli::parse_from(["gpterm", "cache", "info", "--json"]);
    let mut out_info = Vec::new();
    run_cli(
        &cli_info,
        &config,
        &service,
        true,
        &mut out_info,
        &mut Vec::new(),
    )
    .await
    .expect("cache info");
    let stats: serde_json::Value = serde_json::from_slice(&out_info).expect("cache info json");
    assert!(stats["entry_count"].as_u64().unwrap_or(0) >= 1);

    let cli_clear = Cli::parse_from(["gpterm", "cache", "clear", "--cli"]);
    let mut out_clear = Vec::new();
    run_cli(
        &cli_clear,
        &config,
        &service,
        true,
        &mut out_clear,
        &mut Vec::new(),
    )
    .await
    .expect("cache clear");
    let clear_str = String::from_utf8(out_clear).expect("utf8");
    assert!(clear_str.contains("Cache cleared."));
}

#[tokio::test]
async fn renders_race_classification_with_avg_speed_and_normalized_status() {
    let server = setup_mock_server().await;
    let temp = TempDir::new().expect("tempdir");
    let config = AppConfig::default();

    let cli_rac = Cli::parse_from([
        "gpterm",
        "session",
        "RAC",
        "--event",
        "THA",
        "--season",
        "2025",
        "--cli",
        "--no-color",
        "--lang",
        "fr",
    ]);
    let service = mock_service(&server, &temp, &cli_rac).expect("mock service");
    let mut out_rac = Vec::new();
    run_cli(
        &cli_rac,
        &config,
        &service,
        true,
        &mut out_rac,
        &mut Vec::new(),
    )
    .await
    .expect("race session classification");
    let rac_str = String::from_utf8(out_rac).expect("utf8");
    assert!(rac_str.contains("MOY KM/H"));
    assert!(!rac_str.contains("OUTSTND"));
    assert!(!rac_str.contains("NOTFINISHFIRST"));
}

#[tokio::test]
async fn emits_dev_request_traces_to_stderr_while_keeping_json_stdout_clean() {
    let server = setup_mock_server().await;
    let temp = TempDir::new().expect("tempdir");
    let config = AppConfig::default();

    let cli_dev = Cli::parse_from([
        "gpterm",
        "standings",
        "bmw",
        "--season",
        "2025",
        "--json",
        "--dev",
    ]);
    let service = mock_service(&server, &temp, &cli_dev).expect("mock service");

    let mut out_first = Vec::new();
    let mut err_first = Vec::new();
    run_cli(
        &cli_dev,
        &config,
        &service,
        true,
        &mut out_first,
        &mut err_first,
    )
    .await
    .expect("bmw json dev first");

    let parsed: serde_json::Value =
        serde_json::from_slice(&out_first).expect("stdout must remain pure JSON");
    assert_eq!(parsed["season_year"], 2025);
    let err_first_str = String::from_utf8(err_first).expect("utf8 stderr");
    assert!(err_first_str.contains("[dev]"));
    assert!(err_first_str.contains("HTTP 200"));
    assert!(err_first_str.contains("/motogp/v1/results/seasons"));
    assert!(err_first_str.contains("/motogp/v1/results/standings/bmwaward"));

    // Second call uses the disk cache and logs CACHE traces to stderr
    let mut out_second = Vec::new();
    let mut err_second = Vec::new();
    run_cli(
        &cli_dev,
        &config,
        &service,
        true,
        &mut out_second,
        &mut err_second,
    )
    .await
    .expect("bmw json dev second");

    let _: serde_json::Value =
        serde_json::from_slice(&out_second).expect("second stdout pure JSON");
    let err_second_str = String::from_utf8(err_second).expect("utf8 stderr");
    assert!(err_second_str.contains("[dev]"));
    assert!(err_second_str.contains("CACHE"));
}

#[tokio::test]
async fn renders_native_v2_teams_and_constructors_standings() {
    let server = setup_mock_server().await;
    let temp = TempDir::new().expect("tempdir");
    let config = AppConfig::default();

    let cli_teams = Cli::parse_from([
        "gpterm",
        "standings",
        "teams",
        "--season",
        "2025",
        "--cli",
        "--no-color",
        "--lang",
        "fr",
    ]);
    let service = mock_service(&server, &temp, &cli_teams).expect("mock service");
    let mut out_teams = Vec::new();
    run_cli(
        &cli_teams,
        &config,
        &service,
        true,
        &mut out_teams,
        &mut Vec::new(),
    )
    .await
    .expect("teams standings");
    let teams_str = String::from_utf8(out_teams).expect("utf8");
    assert!(teams_str.contains("Classement Équipes"));
    assert!(teams_str.contains("Aprilia Racing"));
    assert!(teams_str.contains("835"));
    assert!(!teams_str.contains("Calculé à partir des points pilotes"));

    let cli_ctors = Cli::parse_from([
        "gpterm",
        "standings",
        "constructors",
        "--season",
        "2025",
        "--cli",
        "--no-color",
        "--lang",
        "en",
    ]);
    let mut out_ctors = Vec::new();
    run_cli(
        &cli_ctors,
        &config,
        &service,
        true,
        &mut out_ctors,
        &mut Vec::new(),
    )
    .await
    .expect("constructors standings");
    let ctors_str = String::from_utf8(out_ctors).expect("utf8");
    assert!(ctors_str.contains("Aprilia"));
    assert!(ctors_str.contains("635"));
}

#[tokio::test]
async fn cli_live_renders_red_flag_interrupted_and_delayed_badges_accurately() {
    let config = AppConfig::default();

    for (status_code, expected_badge) in [
        ("R", "[RED FLAG]"),
        ("I", "[INTERRUPTED]"),
        ("D", "[DELAYED]"),
        ("F", "[FINISHED]"),
    ] {
        let server = MockServer::start().await;
        let payload = format!(
            r#"{{
                "head": {{
                    "category": "MotoGP",
                    "event_tv_name": "THAILAND GP",
                    "event_shortname": "THA",
                    "circuit_name": "Chang International Circuit",
                    "session_shortname": "RAC",
                    "session_status_id": "{status_code}"
                }},
                "rider": {{}}
            }}"#
        );
        Mock::given(method("GET"))
            .and(path("/timing-gateway/livetiming-lite"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(payload, "application/json"))
            .mount(&server)
            .await;

        let temp = TempDir::new().expect("tempdir");
        let cli = Cli::parse_from(["gpterm", "live", "--cli", "--no-color", "--lang", "en"]);
        let service = mock_service(&server, &temp, &cli).expect("mock service");
        let mut out = Vec::new();
        let mut err = Vec::new();
        run_cli(&cli, &config, &service, true, &mut out, &mut err)
            .await
            .expect("live cli render");
        let stdout_str = String::from_utf8(out).expect("utf8");
        assert!(
            stdout_str.contains(expected_badge),
            "expected {expected_badge} for status '{status_code}', got: {stdout_str}"
        );
        if status_code != "F" {
            assert!(
                !stdout_str.contains("[FINISHED]"),
                "status '{status_code}' must not be mislabeled as FINISHED"
            );
        }
    }
}
