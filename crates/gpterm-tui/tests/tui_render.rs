//! Deterministic `ratatui::backend::TestBackend` rendering, keyboard navigation,
//! multi-era 2027+ cutoff, `TrackWeather`, i18n (`en`/`fr`), and SVG/PNG decode tests.

use std::io::Cursor;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use gpterm_api::{EventUuid, SeasonYear, SessionKind, SessionUuid};
use gpterm_core::domain::{
    BmwAwardRow, BmwAwardStandings, ClassificationRow, EventDetail, EventSummary, GridEntry,
    GroupStandingRow, GroupStandings, LiveRiderRow, LiveTimingSnapshot, RiderProfile,
    SessionClassification, SessionSummary, SpeedKind, TeamProfile,
};
use gpterm_core::{
    GridTarget, Locale, OfficialColorPair, QualifyingCutoff, Route, StandingsKind, TrackWeather,
    WeekendFormat,
};
use gpterm_tui::{
    CalendarDrill, ColorMode, StandingsData, Tab, TuiApp, TuiCommand, TuiOptions, TuiTheme,
    decode_image_bytes, map_key_event, render,
};
use image::{ImageFormat, Rgba, RgbaImage};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn render_to_string(app: &mut TuiApp, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let Ok(mut terminal) = Terminal::new(backend);
    let _ = terminal.draw(|frame| render(frame, app));
    let buf = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            out.push_str(buf[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

fn sample_live_snapshot() -> LiveTimingSnapshot {
    let ducati = OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff"));
    let honda = OfficialColorPair::from_api_hex(Some("#e50000"), Some("#ffffff"));
    LiveTimingSnapshot {
        category: "MotoGP".to_owned(),
        event_name: "VALENCIA TEST".to_owned(),
        circuit_name: "Circuit Ricardo Tormo".to_owned(),
        session_shortname: "FP2".to_owned(),
        session_kind: SessionKind::FreePractice,
        is_live: true,
        status_code: Some("S".to_owned()),
        date_formatted: Some("Tue 1 Dec 2026".to_owned()),
        remaining: Some("42:10".to_owned()),
        country_iso: Some("ES".to_owned()),
        flag_emoji: Some("🇪🇸".to_owned()),
        circuit_asset_url: Some("https://resources.motogp.com/valencia.svg".to_owned()),
        riders: vec![
            LiveRiderRow {
                position: Some(1),
                rider_number: "93".to_owned(),
                rider_name: "Marc MARQUEZ".to_owned(),
                nation: Some("ESP".to_owned()),
                flag_emoji: Some("🇪🇸".to_owned()),
                team_name: Some("Ducati Lenovo Team".to_owned()),
                bike_name: Some("Ducati".to_owned()),
                best_lap: Some("1'29.102".to_owned()),
                last_lap: Some("1'29.450".to_owned()),
                laps: Some(24),
                gap_first: Some("0.000".to_owned()),
                gap_prev: None,
                status: Some("CL".to_owned()),
                on_pit: false,
                color: ducati,
            },
            LiveRiderRow {
                position: Some(2),
                rider_number: "20".to_owned(),
                rider_name: "Fabio QUARTARARO".to_owned(),
                nation: Some("FRA".to_owned()),
                flag_emoji: Some("🇫🇷".to_owned()),
                team_name: Some("Honda HRC Castrol".to_owned()),
                bike_name: Some("Honda".to_owned()),
                best_lap: Some("1'29.310".to_owned()),
                last_lap: Some("1'29.800".to_owned()),
                laps: Some(19),
                gap_first: Some("+0.208".to_owned()),
                gap_prev: Some("+0.208".to_owned()),
                status: Some("CL".to_owned()),
                on_pit: true,
                color: honda,
            },
        ],
    }
}

fn sample_weather() -> TrackWeather {
    TrackWeather {
        track: Some("Dry".to_owned()),
        weather: Some("Partly-Cloudy".to_owned()),
        air_temp: Some("36°C".to_owned()),
        ground_temp: Some("50°C".to_owned()),
        humidity: Some("41%".to_owned()),
    }
}

fn sample_event_detail_2027() -> EventDetail {
    EventDetail {
        season_year: SeasonYear::new(2027),
        category_name: "MotoGP™".to_owned(),
        event: EventSummary {
            id: EventUuid::new("ev-2027"),
            broadcast_id: None,
            short_name: "THA".to_owned(),
            name: "PT Grand Prix of Thailand".to_owned(),
            circuit_name: "Chang International Circuit".to_owned(),
            country_name: "Thailand".to_owned(),
            country_iso: Some("TH".to_owned()),
            flag_emoji: Some("🇹🇭".to_owned()),
            date_start: Some("2027-02-26".to_owned()),
            date_end: Some("2027-02-28".to_owned()),
            is_test: false,
            status: Some("FINISHED".to_owned()),
        },
        weekend_format: WeekendFormat::SprintSplitGrid2027,
        sessions: vec![
            SessionSummary {
                id: SessionUuid::new("sq-2027"),
                short_label: "SQ".to_owned(),
                raw_type: "SQ".to_owned(),
                number: None,
                kind: SessionKind::SprintQualifying,
                status: Some("FINISHED".to_owned()),
                date: None,
                conditions: Some("Dry / Partly-Cloudy".to_owned()),
                weather: Some(sample_weather()),
                qualifying_cutoff: None,
                grid_target: Some(GridTarget::SprintOnly),
            },
            SessionSummary {
                id: SessionUuid::new("q1-2027"),
                short_label: "Q1".to_owned(),
                raw_type: "Q".to_owned(),
                number: Some(1),
                kind: SessionKind::Qualifying,
                status: Some("FINISHED".to_owned()),
                date: None,
                conditions: None,
                weather: Some(sample_weather()),
                qualifying_cutoff: Some(QualifyingCutoff {
                    direct_advancers: 12,
                    target_phase: "Q2".to_owned(),
                }),
                grid_target: Some(GridTarget::GrandPrixOnly),
            },
        ],
        starting_grid: vec![GridEntry {
            position: 1,
            rider_name: "Marc Marquez".to_owned(),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            team_name: Some("Ducati Lenovo Team".to_owned()),
            qualifying_time: Some("1'28.782".to_owned()),
            color: OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff")),
        }],
        flag_image_url: None,
        circuit_image_url: Some("https://resources.motogp.com/tha.svg".to_owned()),
    }
}

fn sample_q1_2027_classification() -> SessionClassification {
    let mut rows = Vec::new();
    for pos in 1..=14_u32 {
        rows.push(ClassificationRow {
            position: if pos <= 13 { Some(pos) } else { None },
            rider_number: Some(pos + 10),
            rider_name: format!("Rider {pos:02}"),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            team_name: Some("MotoGP Factory".to_owned()),
            constructor_name: Some("Ducati".to_owned()),
            time_or_best_lap: Some(format!("1'29.{pos:03}")),
            gap_first: Some(format!("0.{pos:03}")),
            total_laps: Some(12),
            speed_kmh: Some(348.5),
            points: None,
            status: Some(if pos == 14 { "DNF" } else { "CL" }.to_owned()),
            color: OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff")),
        });
    }

    SessionClassification {
        season_year: SeasonYear::new(2027),
        category_name: "MotoGP™".to_owned(),
        event_name: "PT Grand Prix of Thailand".to_owned(),
        session: SessionSummary {
            id: SessionUuid::new("q1-2027"),
            short_label: "Q1".to_owned(),
            raw_type: "Q".to_owned(),
            number: Some(1),
            kind: SessionKind::Qualifying,
            status: Some("FINISHED".to_owned()),
            date: None,
            conditions: None,
            weather: Some(sample_weather()),
            qualifying_cutoff: Some(QualifyingCutoff {
                direct_advancers: 12,
                target_phase: "Q2".to_owned(),
            }),
            grid_target: Some(GridTarget::GrandPrixOnly),
        },
        weekend_format: WeekendFormat::SprintSplitGrid2027,
        speed_kind: SpeedKind::Top,
        rows,
        pdf_url: None,
    }
}

#[test]
fn renders_live_view_wide_and_compact_responsively() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: false,
        use_colors: false,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.live = Some(sample_live_snapshot());
    app.live_table.select(Some(0));

    let wide = render_to_string(&mut app, 120, 32);
    assert!(wide.contains("GPterm"));
    assert!(wide.contains("VALENCIA TEST"));
    assert!(wide.contains("Marc MARQUEZ"));
    assert!(wide.contains("Fabio QUARTARARO"));
    assert!(wide.contains("PIT"));
    assert!(wide.contains("Details & Visuals"));
    assert!(wide.contains("Images disabled (--no-images)"));

    let compact = render_to_string(&mut app, 80, 24);
    assert!(compact.contains("Marc MARQUEZ"));
    assert!(!compact.contains("Details & Visuals"));
}

#[test]
fn renders_standings_deep_link_bmw_and_derived_teams_note() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Standings {
            kind: StandingsKind::BmwAward,
            season: Some(SeasonYear::new(2025)),
            category: None,
        },
        ..TuiOptions::default()
    });
    assert_eq!(app.active_tab, Tab::Standings);
    assert_eq!(app.standings_kind, StandingsKind::BmwAward);

    app.standings = Some(StandingsData::BmwAward(BmwAwardStandings {
        season_year: SeasonYear::new(2025),
        rows: vec![BmwAwardRow {
            position: 1,
            rider_number: Some(93),
            rider_name: "Marc Marquez".to_owned(),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            team_name: Some("Ducati Lenovo Team".to_owned()),
            constructor_name: Some("Ducati".to_owned()),
            points: 351.0,
            color: OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff")),
        }],
        pdf_url: None,
    }));
    app.standings_table.select(Some(0));

    let bmw_screen = render_to_string(&mut app, 120, 30);
    assert!(bmw_screen.contains("BMW M Award"));
    assert!(bmw_screen.contains("Marc Marquez"));
    assert!(bmw_screen.contains("351"));

    // Cycle sub-tab to Teams and verify derived standings note
    assert!(app.apply_command(TuiCommand::NextSubTab));
    assert_eq!(app.standings_kind, StandingsKind::Teams);
    app.standings = Some(StandingsData::Teams(GroupStandings {
        season_year: SeasonYear::new(2025),
        category_name: "MotoGP™".to_owned(),
        is_derived: true,
        rows: vec![GroupStandingRow {
            position: 1,
            name: "Ducati Lenovo Team".to_owned(),
            subtitle: Some("Ducati".to_owned()),
            points: 700.0,
            race_wins: 14,
            sprint_wins: 12,
            color: OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff")),
        }],
        pdf_url: None,
    }));

    let teams_screen = render_to_string(&mut app, 120, 30);
    assert!(teams_screen.contains("Ducati Lenovo Team"));
    assert!(teams_screen.contains("Aggregated from"));
    assert!(teams_screen.contains("rider"));
}

#[test]
fn renders_2027_event_detail_and_session_classification_with_weather_and_cutoff() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::EventDetail {
            event_query: Some("THA".to_owned()),
            season: Some(SeasonYear::new(2027)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    assert_eq!(app.active_tab, Tab::Calendar);
    assert!(matches!(app.calendar_drill, CalendarDrill::Event { .. }));

    app.event_detail = Some(sample_event_detail_2027());
    app.event_sessions_table.select(Some(0));

    let ev_screen = render_to_string(&mut app, 128, 36);
    assert!(ev_screen.contains("2027+ Format"));
    assert!(ev_screen.contains("Sprint Grid"));
    assert!(ev_screen.contains("Top 12 → Q2"));
    assert!(ev_screen.contains("Track Weather"));
    assert!(ev_screen.contains("36°C"));
    assert!(ev_screen.contains("50°C"));
    assert!(ev_screen.contains("41%"));

    // Drill down to Q1 classification and verify cutoff separator + TOP KM/H + DNF + weather
    app.calendar_drill = CalendarDrill::Session {
        session_query: "Q1".to_owned(),
        event_query: Some("THA".to_owned()),
    };
    app.session_classification = Some(sample_q1_2027_classification());
    app.session_table.select(Some(0));

    let cls_screen = render_to_string(&mut app, 128, 36);
    assert!(cls_screen.contains("TOP KM/H"));
    assert!(cls_screen.contains("Top 12 → Q2"));
    assert!(cls_screen.contains("DNF"));
    assert!(cls_screen.contains("Partly-Cloudy"));
    assert!(cls_screen.contains("Track Weather"));

    // Toggle French locale (`L`) and open help overlay (`?`)
    assert!(!app.apply_command(TuiCommand::ToggleLocale));
    assert_eq!(app.locale, Locale::Fr);
    let fr_screen = render_to_string(&mut app, 128, 36);
    assert!(fr_screen.contains("MAX KM/H"));
    assert!(fr_screen.contains("Météo Piste"));

    assert!(!app.apply_command(TuiCommand::ToggleHelp));
    let help_screen = render_to_string(&mut app, 128, 36);
    assert!(help_screen.contains("Raccourcis Clavier"));
}

#[test]
fn renders_riders_and_teams_tabs_and_monochrome_theme() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        use_colors: false,
        show_images: false,
        initial_route: Route::Riders {
            season: Some(SeasonYear::new(2025)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.theme = TuiTheme::new(ColorMode::Monochrome);
    app.riders = vec![RiderProfile {
        id: None,
        full_name: "Fabio Quartararo".to_owned(),
        number: Some(20),
        country_iso: Some("FR".to_owned()),
        flag_emoji: Some("🇫🇷".to_owned()),
        flag_url: None,
        category_name: Some("MotoGP™".to_owned()),
        team_name: Some("Monster Energy Yamaha".to_owned()),
        constructor_name: Some("Yamaha".to_owned()),
        color: OfficialColorPair::from_api_hex(Some("#0022aa"), Some("#ffffff")),
        portrait_url: None,
    }];
    app.riders_table.select(Some(0));

    let riders_screen = render_to_string(&mut app, 120, 30);
    assert!(riders_screen.contains("Fabio Quartararo"));
    assert!(riders_screen.contains("#0022aa"));

    assert!(app.apply_command(TuiCommand::SelectTab(Tab::Teams)));
    app.teams = vec![TeamProfile {
        id: None,
        name: "Ducati Lenovo Team".to_owned(),
        constructor_name: Some("Ducati".to_owned()),
        team_type: Some("Official".to_owned()),
        color: OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff")),
        rider_names: vec!["Francesco Bagnaia".to_owned(), "Marc Marquez".to_owned()],
        picture_url: None,
    }];
    app.teams_table.select(Some(0));

    let teams_screen = render_to_string(&mut app, 120, 30);
    assert!(teams_screen.contains("Ducati Lenovo Team"));
    assert!(teams_screen.contains("Francesco Bagnaia"));
}

#[test]
fn decodes_official_svg_via_resvg_and_png_via_image() {
    let svg =
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32" viewBox="0 0 64 32">
        <rect x="0" y="0" width="64" height="32" fill="#e10600"/>
        <circle cx="32" cy="16" r="10" fill="#ffffff"/>
    </svg>"##;
    let decoded_svg = decode_image_bytes(svg, Some("image/svg+xml"), Some("https://cdn/val.svg"))
        .expect("svg rasterization");
    assert!(decoded_svg.width() >= 64);
    assert!(decoded_svg.height() >= 32);

    // Encode a minimal 4x4 PNG in memory and verify raster decoding
    let img = RgbaImage::from_pixel(4, 4, Rgba([225, 6, 0, 255]));
    let mut png_bytes = Cursor::new(Vec::new());
    img.write_to(&mut png_bytes, ImageFormat::Png)
        .expect("encode png");
    let decoded_png = decode_image_bytes(
        png_bytes.get_ref(),
        Some("image/png"),
        Some("https://cdn/rider.png"),
    )
    .expect("png decode");
    assert_eq!(decoded_png.width(), 4);
    assert_eq!(decoded_png.height(), 4);

    assert!(decode_image_bytes(&[], None, None).is_err());
    assert!(decode_image_bytes(b"not an image", Some("image/png"), None).is_err());
}

#[test]
fn keyboard_mapper_ignores_release_and_handles_help_and_ctrl_c() {
    let release_q = KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Release,
        state: crossterm::event::KeyEventState::NONE,
    };
    assert_eq!(map_key_event(release_q, false), None);

    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(map_key_event(ctrl_c, false), Some(TuiCommand::Quit));
    assert_eq!(map_key_event(ctrl_c, true), Some(TuiCommand::Quit));

    // When help overlay is open, 'q' closes help instead of quitting
    let press_q = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    assert_eq!(map_key_event(press_q, true), Some(TuiCommand::ToggleHelp));
    assert_eq!(map_key_event(press_q, false), Some(TuiCommand::Quit));
}
