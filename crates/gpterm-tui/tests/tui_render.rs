//! Deterministic `ratatui::backend::TestBackend` rendering, keyboard navigation,
//! multi-era 2027+ cutoff, `TrackWeather`, i18n (`en`/`fr`), and SVG/PNG decode tests.

use std::io::Cursor;

use chrono::{TimeZone, Utc};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use gpterm_api::{EventUuid, SeasonYear, SessionKind, SessionUuid};
use gpterm_core::domain::{
    BmwAwardRow, BmwAwardStandings, ClassificationRow, EventDetail, EventSummary, GridEntry,
    GroupStandingRow, GroupStandings, LiveRiderRow, LiveTimingSnapshot, RiderProfile,
    RiderStandings, Season, SessionClassification, SessionSummary, SpeedKind, TeamProfile,
};
use gpterm_core::{
    CircuitSpecs, GridTarget, Locale, OfficialColorPair, QualifyingCutoff, Route, StandingsKind,
    TrackWeather, UpcomingSchedule, WeekendFormat, format_countdown,
};
use gpterm_tui::views::{contextual_footer_bar, format_country_tag, truncate_with_ellipsis};
use gpterm_tui::{
    CalendarDrill, ColorMode, StandingsData, Tab, TuiApp, TuiCommand, TuiOptions, TuiTheme,
    decode_image_bytes, map_key_event, render, render_braille_circuit,
};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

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
        event_short_name: Some("VC1".to_owned()),
        season_year: Some(SeasonYear::new(2027)),
        circuit_name: "Circuit Ricardo Tormo".to_owned(),
        session_shortname: "FP2".to_owned(),
        session_name: Some("Session 2".to_owned()),
        session_kind: SessionKind::FreePractice,
        is_live: true,
        status_code: Some("S".to_owned()),
        date_formatted: Some("13:20 - 01/12/2026".to_owned()),
        total_laps: None,
        remaining: Some("42:10".to_owned()),
        country_iso: Some("ES".to_owned()),
        flag_emoji: Some("🇪🇸".to_owned()),
        circuit_asset_url: Some("https://resources.motogp.com/valencia.svg".to_owned()),
        circuit_specs: Some(CircuitSpecs {
            length_m: Some(4005),
            width_m: Some(12),
            longest_straight_m: Some(876),
            left_corners: Some(9),
            right_corners: Some(5),
            constructed: Some(1999),
        }),
        weather: Some(sample_weather()),
        active_schedule_slot: None,
        next_up: Some(UpcomingSchedule {
            is_next_event: false,
            event_name: "VALENCIA TEST".to_owned(),
            event_short_name: Some("VC1".to_owned()),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            circuit_name: Some("Circuit Ricardo Tormo".to_owned()),
            event_categories: vec!["MotoGP".to_owned()],
            category_name: Some("Moto3".to_owned()),
            session_label: Some("FP1".to_owned()),
            start_iso: Some("2026-12-02T14:00:00+00:00".to_owned()),
            end_iso: Some("2026-12-02T14:45:00+00:00".to_owned()),
        }),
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
                best_lap_num: Some(18),
                last_lap: Some("1'29.450".to_owned()),
                laps: Some(24),
                gap_first: Some("0.000".to_owned()),
                gap_prev: None,
                status: Some("CL".to_owned()),
                track_status: Some("O".to_owned()),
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
                best_lap_num: Some(15),
                last_lap: Some("1'29.800".to_owned()),
                laps: Some(19),
                gap_first: Some("0.208".to_owned()),
                gap_prev: Some("0.077".to_owned()),
                status: Some("CL".to_owned()),
                track_status: Some("B".to_owned()),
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
            categories: vec!["MotoGP".to_owned(), "Moto2".to_owned(), "Moto3".to_owned()],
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
                broadcast_start_iso: Some("2027-02-27T11:00:00+0700".to_owned()),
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
                broadcast_start_iso: Some("2027-02-27T14:50:00+0700".to_owned()),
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
        circuit_specs: Some(CircuitSpecs {
            length_m: Some(4554),
            width_m: Some(12),
            longest_straight_m: Some(1000),
            left_corners: Some(5),
            right_corners: Some(7),
            constructed: Some(2014),
        }),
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
            broadcast_start_iso: Some("2027-02-27T14:50:00+0700".to_owned()),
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
        api_blocked: false,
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
        api_blocked: false,
    }));

    let teams_screen = render_to_string(&mut app, 120, 30);
    assert!(teams_screen.contains("Ducati Lenovo Team"));
    assert!(teams_screen.contains("Calculated from"));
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
        legacy_id: Some(8020),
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
        legacy_id: None,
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

    // Vector circuit SVGs rasterize cleanly up to 1920px on the long edge for sharp fullscreen zoom.
    let hd_svg =
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200" viewBox="0 0 400 200">
        <rect x="0" y="0" width="400" height="200" fill="#181a20"/>
        <path d="M 20 100 L 380 100" stroke="#e10600" stroke-width="6"/>
    </svg>"##;
    let decoded_hd =
        decode_image_bytes(hd_svg, Some("image/svg+xml"), Some("https://cdn/info.svg"))
            .expect("hd svg rasterization");
    assert_eq!(decoded_hd.width(), 1920);
    assert_eq!(decoded_hd.height(), 960);
}

#[test]
fn keyboard_mapper_ignores_release_and_handles_help_and_ctrl_c() {
    let release_q = KeyEvent {
        code: KeyCode::Char('q'),
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Release,
        state: crossterm::event::KeyEventState::NONE,
    };
    assert_eq!(map_key_event(release_q, false, false), None);

    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(map_key_event(ctrl_c, false, false), Some(TuiCommand::Quit));
    assert_eq!(map_key_event(ctrl_c, true, false), Some(TuiCommand::Quit));
    assert_eq!(map_key_event(ctrl_c, false, true), Some(TuiCommand::Quit));

    // When help overlay is open, 'q' closes help instead of quitting
    let press_q = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    assert_eq!(
        map_key_event(press_q, true, false),
        Some(TuiCommand::ToggleHelp)
    );
    assert_eq!(
        map_key_event(press_q, false, true),
        Some(TuiCommand::ToggleCircuitZoom)
    );
    assert_eq!(map_key_event(press_q, false, false), Some(TuiCommand::Quit));
}

#[test]
fn uses_ascii_iso_tags_sets_needs_clear_and_renders_empty_calendar_hint() {
    assert_eq!(format_country_tag(Some("ES")), "[ES] ");
    assert_eq!(format_country_tag(Some("FRA")), "[FR] ");
    assert_eq!(format_country_tag(Some("SPA")), "[ES] ");
    assert_eq!(format_country_tag(None), "");

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Calendar {
            season: Some(SeasonYear::new(2027)),
            include_tests: false,
        },
        ..TuiOptions::default()
    });
    let empty_en = render_to_string(&mut app, 120, 28);
    assert!(empty_en.contains("No Grands Prix published"));
    assert!(empty_en.contains("'t'"));
    assert!(
        !empty_en
            .chars()
            .any(|c| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c))
    );

    let _ = app.take_needs_redraw();
    app.apply_command(TuiCommand::ToggleLocale);
    assert!(app.take_needs_redraw());
    assert!(!app.take_needs_clear());
    let empty_fr = render_to_string(&mut app, 120, 28);
    assert!(empty_fr.contains("Aucun Grand Prix publié"));
}

#[test]
fn truncates_overflowing_table_cells_with_ellipsis() {
    assert_eq!(truncate_with_ellipsis("MotoGP", 10), "MotoGP");
    assert_eq!(
        truncate_with_ellipsis("Gran Premio de España", 12),
        "Gran Premio…"
    );
    assert_eq!(truncate_with_ellipsis("Long", 1), "…");
    assert_eq!(truncate_with_ellipsis("Long", 0), "");

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Calendar {
            season: Some(SeasonYear::new(2025)),
            include_tests: false,
        },
        ..TuiOptions::default()
    });
    app.calendar_events = vec![EventSummary {
        id: EventUuid::new("ev-long"),
        broadcast_id: None,
        short_name: "VAL".to_owned(),
        name: "Very Long Sponsored Motul Grand Prix of the Valencian Community Championship"
            .to_owned(),
        circuit_name: "Circuit Ricardo Tormo Comunitat Valenciana".to_owned(),
        country_name: "Spain".to_owned(),
        country_iso: Some("ES".to_owned()),
        flag_emoji: Some("🇪🇸".to_owned()),
        date_start: Some("2025-11-14".to_owned()),
        date_end: Some("2025-11-16".to_owned()),
        is_test: false,
        status: Some("FINISHED".to_owned()),
        categories: Vec::new(),
    }];
    app.calendar_table.select(Some(0));

    let narrow_emoji = render_to_string(&mut app, 88, 20);
    assert!(narrow_emoji.contains("🇪🇸"));
    assert!(narrow_emoji.contains('…'));

    app.emoji_flags = false;
    let narrow_ascii = render_to_string(&mut app, 88, 20);
    assert!(narrow_ascii.contains("[ES]"));
    assert!(narrow_ascii.contains('…'));
    assert!(
        !narrow_ascii
            .chars()
            .any(|c| ('\u{1F1E6}'..='\u{1F1FF}').contains(&c))
    );
}

#[test]
fn underlines_only_exact_sub_tab_text_without_surrounding_spaces() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Standings {
            kind: StandingsKind::Riders,
            season: Some(SeasonYear::new(2025)),
            category: None,
        },
        ..TuiOptions::default()
    });
    let backend = TestBackend::new(120, 28);
    let Ok(mut terminal) = Terminal::new(backend);
    let _ = terminal.draw(|frame| render(frame, &mut app));
    let buf = terminal.backend().buffer();

    // Row 4 is the inner row of the Standings sub-tab block (header is 0..3, sub-tabs 3..6).
    let y = 4_u16;
    let row_text: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
    let riders_byte = row_text.find("Riders").expect("Riders sub-tab present");
    let riders_x = u16::try_from(row_text[..riders_byte].chars().count()).expect("x fits u16");

    // Surrounding spaces must NOT be underlined
    assert!(
        !buf[(riders_x - 1, y)]
            .modifier
            .contains(Modifier::UNDERLINED)
    );
    assert!(
        !buf[(riders_x + 6, y)]
            .modifier
            .contains(Modifier::UNDERLINED)
    );
    // Every character of "Riders" MUST be underlined
    for offset in 0..6_u16 {
        assert!(
            buf[(riders_x + offset, y)]
                .modifier
                .contains(Modifier::UNDERLINED)
        );
    }
}

#[test]
fn composites_transparent_white_silhouette_png_onto_dark_matte_instead_of_white_square() {
    // Reproduces MotoGP `simple/*.png`: transparent white pixels [255,255,255,0] with white lines
    let mut img = RgbaImage::from_pixel(24, 24, Rgba([255, 255, 255, 0]));
    for i in 8..16 {
        img.put_pixel(i, 12, Rgba([255, 255, 255, 255]));
        img.put_pixel(12, i, Rgba([255, 255, 255, 255]));
    }
    let mut png_bytes = Cursor::new(Vec::new());
    img.write_to(&mut png_bytes, ImageFormat::Png)
        .expect("encode transparent white png");

    let decoded = decode_image_bytes(
        png_bytes.get_ref(),
        Some("image/png"),
        Some("https://photos.motogp.com/simple/cat.png"),
    )
    .expect("decode composited png");

    assert!(!decoded.color().has_alpha());
    // Corner pixel (originally transparent [255,255,255,0]) must now be dark matte, NOT white!
    let corner = decoded.get_pixel(0, 0);
    assert!(corner[0] < 60 && corner[1] < 60 && corner[2] < 60);
    // Center cross pixel must remain bright white
    let center = decoded.get_pixel(decoded.width() / 2, decoded.height() / 2);
    assert!(center[0] > 220 && center[1] > 220 && center[2] > 220);
}

#[test]
fn shows_starting_grid_only_for_race_or_sprint_and_scales_dynamically_with_panel_height() {
    let mut detail = sample_event_detail_2027();
    detail.sessions.push(SessionSummary {
        id: SessionUuid::new("rac-2027"),
        short_label: "RAC".to_owned(),
        raw_type: "RAC".to_owned(),
        number: None,
        kind: SessionKind::Race,
        status: Some("FINISHED".to_owned()),
        date: None,
        broadcast_start_iso: Some("2027-02-28T15:00:00+0700".to_owned()),
        conditions: None,
        weather: Some(sample_weather()),
        qualifying_cutoff: None,
        grid_target: None,
    });
    detail.starting_grid = (1..=14_u32)
        .map(|pos| GridEntry {
            position: pos,
            rider_name: format!("Grid Rider {pos:02}"),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            team_name: Some("MotoGP Team".to_owned()),
            qualifying_time: None,
            color: OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff")),
        })
        .collect();

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: false,
        initial_route: Route::EventDetail {
            event_query: Some("THA".to_owned()),
            season: Some(SeasonYear::new(2027)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.event_detail = Some(detail);

    // Selecting SQ (index 0, non-race) must NOT show Starting Grid, but MUST show Schedule (Your time + Track time)
    app.event_sessions_table.select(Some(0));
    let non_race_screen = render_to_string(&mut app, 128, 44);
    assert!(!non_race_screen.contains("Starting Grid"));
    assert!(non_race_screen.contains("Schedule"));
    assert!(non_race_screen.contains("Your time:"));
    assert!(non_race_screen.contains("Track time:"));
    assert!(non_race_screen.contains("UTC+7"));

    // Selecting RAC (index 2, race) MUST show Starting Grid with more than 6 riders on tall panel
    app.event_sessions_table.select(Some(2));
    let race_screen = render_to_string(&mut app, 128, 44);
    assert!(race_screen.contains("Starting Grid"));
    assert!(race_screen.contains("Grid Rider 01"));
    assert!(race_screen.contains("Grid Rider 08"));
}

#[test]
fn locks_season_and_category_on_live_tab_and_renders_contextual_footer_and_next_countdown() {
    let fixed_now = Utc
        .with_ymd_and_hms(2026, 12, 2, 12, 0, 0)
        .single()
        .expect("valid utc");
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: false,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.now_override = Some(fixed_now);
    app.seasons = vec![
        Season {
            id: gpterm_api::SeasonUuid::new("s-2027"),
            year: SeasonYear::new(2027),
            is_current: true,
        },
        Season {
            id: gpterm_api::SeasonUuid::new("s-2026"),
            year: SeasonYear::new(2026),
            is_current: false,
        },
    ];

    // Finished live session with next session in 2 hours -> Standby (not actively polling!)
    let mut snap = sample_live_snapshot();
    snap.is_live = false;
    app.live = Some(snap);
    app.live_table.select(Some(0));

    // Locked on Live: season/category keys must be ignored
    assert!(!app.apply_command(TuiCommand::PrevSeason));
    assert!(!app.apply_command(TuiCommand::NextSeason));
    assert!(!app.apply_command(TuiCommand::CycleCategory));
    assert!(!app.is_live_polling_active());

    let live_footer = contextual_footer_bar(&app);
    assert!(!live_footer.contains("Season"));
    assert!(!live_footer.contains("c Cat"));
    assert!(live_footer.contains("Space Auto"));

    let live_screen = render_to_string(&mut app, 128, 42);
    assert!(live_screen.contains("Last Session — Finished"));
    assert!(live_screen.contains("Standby • auto"));
    // `[Standby • auto ...]` sits on the table header row alongside `Last Session — Finished`, not in the top banner.
    let table_header_row = live_screen
        .lines()
        .find(|line| line.contains("Last Session — Finished"))
        .expect("finished table title present");
    assert!(table_header_row.contains("[Standby • auto"));
    assert!(table_header_row.contains('h'));
    let banner_row = live_screen
        .lines()
        .find(|line| line.contains("FINISHED"))
        .expect("FINISHED badge present");
    assert!(!banner_row.contains("Standby"));

    assert!(live_screen.contains("Auto-refresh: resumes"));
    assert!(live_screen.contains("2m before session"));
    assert!(live_screen.contains("Next Session"));
    assert!(live_screen.contains("Moto3 FP1"));
    assert!(live_screen.contains(&format_countdown(2 * 3600, Locale::En)));
    assert!(live_screen.contains("Track Weather"));

    // Verify high-contrast pill styling on FINISHED badge in TrueColor mode
    app.theme = TuiTheme::new(ColorMode::TrueColor);
    let backend = TestBackend::new(128, 36);
    let Ok(mut terminal) = Terminal::new(backend);
    let _ = terminal.draw(|frame| render(frame, &mut app));
    let buf = terminal.backend().buffer();
    let fin_cell = (0..buf.area.height)
        .find_map(|y| {
            let row: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            row.find("FINISHED").map(|byte_idx| {
                let x = u16::try_from(row[..byte_idx].chars().count()).expect("x fits u16");
                buf[(x, y)].bg
            })
        })
        .expect("FINISHED cell found");
    assert_eq!(fin_cell, Color::Rgb(203, 213, 225));

    // Verify RED FLAG state adapts both badge and table title
    if let Some(live) = app.live.as_mut() {
        live.status_code = Some("R".to_owned());
    }
    let red_flag_screen = render_to_string(&mut app, 128, 36);
    assert!(red_flag_screen.contains("RED FLAG"));
    assert!(red_flag_screen.contains("Live Timing — Red Flag"));

    // Restore normal finished state -> at T-1 min before next session, smart polling wakes up automatically
    if let Some(live) = app.live.as_mut() {
        live.status_code = Some("F".to_owned());
    }
    app.now_override = Some(
        Utc.with_ymd_and_hms(2026, 12, 2, 13, 59, 0)
            .single()
            .expect("valid utc"),
    );
    assert!(app.is_live_polling_active());
    let active_screen = render_to_string(&mut app, 128, 36);
    assert!(active_screen.contains("[Auto: 3s]"));
    assert!(active_screen.contains("Auto-refresh: every 3s"));

    // Switch to Standings: footer shows explicit `[ Prev Season` and `] Next Season`
    assert!(app.apply_command(TuiCommand::SelectTab(Tab::Standings)));
    let standings_footer = contextual_footer_bar(&app);
    assert!(standings_footer.contains("[ Prev Season"));
    assert!(standings_footer.contains("] Next Season"));
    assert!(standings_footer.contains("c Cat"));
    assert!(!standings_footer.contains("Space"));
}

#[test]
fn clears_stale_standings_on_sub_tab_switch_and_renders_empty_standings_state() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::Fr,
        initial_route: Route::Standings {
            kind: StandingsKind::BmwAward,
            season: Some(SeasonYear::new(2026)),
            category: None,
        },
        ..TuiOptions::default()
    });
    app.standings = Some(StandingsData::BmwAward(BmwAwardStandings {
        season_year: SeasonYear::new(2026),
        rows: vec![BmwAwardRow {
            position: 1,
            rider_number: Some(93),
            rider_name: "Marc Marquez".to_owned(),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            team_name: None,
            constructor_name: None,
            points: 100.0,
            color: None,
        }],
        pdf_url: None,
        api_blocked: false,
    }));

    // Switching to Teams immediately clears BMW M Award data so it never lingers under Teams
    assert!(app.apply_command(TuiCommand::NextSubTab));
    assert_eq!(app.standings_kind, StandingsKind::Teams);
    assert!(app.standings.is_none());

    // Empty standings payload vs upstream HTTP 424 WAF block
    app.standings = Some(StandingsData::Riders(RiderStandings {
        season_year: SeasonYear::new(2027),
        category_name: "MotoGP™".to_owned(),
        rows: Vec::new(),
        pdf_url: None,
        api_blocked: false,
    }));
    let empty_screen = render_to_string(&mut app, 120, 28);
    assert!(empty_screen.contains("Aucun classement publié"));

    app.standings = Some(StandingsData::Riders(RiderStandings {
        season_year: SeasonYear::new(2026),
        category_name: "MotoGP™".to_owned(),
        rows: Vec::new(),
        pdf_url: None,
        api_blocked: true,
    }));
    let blocked_screen = render_to_string(&mut app, 120, 28);
    assert!(blocked_screen.contains("HTTP 424"));
    assert!(blocked_screen.contains("bloqué par l'API MotoGP"));
}

#[test]
fn aligns_next_event_banner_with_flag_circuit_categories_and_renders_braille_zoom_with_legend() {
    let fixed_now = Utc
        .with_ymd_and_hms(2026, 12, 2, 12, 0, 0)
        .single()
        .expect("valid utc");
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: true,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.theme = TuiTheme::new(ColorMode::TrueColor);
    app.now_override = Some(fixed_now);
    app.use_braille_circuits = true;

    let mut snap = sample_live_snapshot();
    snap.is_live = false;
    snap.next_up = Some(UpcomingSchedule {
        is_next_event: true,
        event_name: "SHAKEDOWN TEST".to_owned(),
        event_short_name: Some("MY1".to_owned()),
        country_iso: Some("MY".to_owned()),
        flag_emoji: Some("🇲🇾".to_owned()),
        circuit_name: Some("Petronas Sepang International Circuit".to_owned()),
        event_categories: vec!["MotoGP".to_owned()],
        category_name: None,
        session_label: None,
        start_iso: Some("2027-01-29T08:00:00+08:00".to_owned()),
        end_iso: None,
    });
    let circuit_url = snap.circuit_asset_url.clone().expect("circuit url");
    app.live = Some(snap);
    app.live_table.select(Some(0));

    // Synthetic circuit image on dark matte with gray track, red FL marker, white Speed Trap
    let mut rgb = RgbImage::from_pixel(40, 40, Rgb([24, 26, 32]));
    for x in 6..34 {
        rgb.put_pixel(x, 10, Rgb([160, 160, 160]));
        rgb.put_pixel(x, 30, Rgb([160, 160, 160]));
    }
    for d in 0..4 {
        rgb.put_pixel(10 + d, 10, Rgb([235, 30, 30]));
        rgb.put_pixel(28 + d, 30, Rgb([250, 250, 250]));
    }
    let dyn_img = DynamicImage::ImageRgb8(rgb);
    let braille_lines = render_braille_circuit(&dyn_img, Rect::new(0, 0, 20, 10), app.theme);
    assert!(braille_lines.iter().any(|l| {
        l.spans.iter().any(|s| {
            s.content
                .chars()
                .any(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
        })
    }));
    assert!(braille_lines.iter().any(|l| {
        l.spans
            .iter()
            .any(|s| s.style.fg == Some(Color::Rgb(235, 38, 32)))
    }));
    assert!(braille_lines.iter().any(|l| {
        l.spans
            .iter()
            .any(|s| s.style.fg == Some(Color::Rgb(245, 245, 245)))
    }));

    app.raw_images.insert(circuit_url, dyn_img);

    let live_screen = render_to_string(&mut app, 136, 58);
    // Verify exact 2-column horizontal alignment:
    // Left edge of the " FINISHED " pill box aligns with "Next Event", and both descriptions align.
    let fin_line = live_screen
        .lines()
        .find(|l| l.contains("FINISHED") && l.contains("VALENCIA TEST"))
        .expect("FINISHED banner line");
    let next_line = live_screen
        .lines()
        .find(|l| l.contains("Next Event") && l.contains("SHAKEDOWN TEST"))
        .expect("Next Event banner line");
    let col_of =
        |line: &str, needle: &str| line[..line.find(needle).expect(needle)].chars().count();
    assert_eq!(
        col_of(fin_line, " FINISHED "),
        col_of(next_line, "Next Event")
    );
    assert_eq!(col_of(fin_line, "🇪🇸"), col_of(next_line, "🇲🇾"));

    // Verify country flag, circuit name, test category, 2027 year + 24h HHhMM client & track times, and compact legend
    assert!(live_screen.contains("🇲🇾"));
    assert!(live_screen.contains("SHAKEDOWN TEST"));
    assert!(live_screen.contains("Petronas Sepang"));
    assert!(live_screen.contains("MotoGP"));
    assert!(live_screen.contains("29/01/2027 "));
    assert!(live_screen.contains("Your time:"));
    assert!(live_screen.contains("Track time:"));
    assert!(live_screen.contains("08h00"));
    assert!(live_screen.contains("UTC+8"));
    assert!(live_screen.contains("FL/I1-I3"));
    assert!(live_screen.contains("Speed Trap"));

    // Toggle 'z' circuit zoom popup and verify full legend + official circuit specs appear
    assert!(!app.apply_command(TuiCommand::ToggleCircuitZoom));
    assert!(app.show_circuit_zoom);
    let zoom_screen = render_to_string(&mut app, 136, 38);
    assert!(zoom_screen.contains("Circuit Map"));
    assert!(zoom_screen.contains("Start/Finish (FL)"));
    assert!(zoom_screen.contains("Speed Trap (S)"));
    // In Braille mode, turn circles are stripped so "Corner numbers" legend is omitted
    assert!(!zoom_screen.contains("Corner numbers"));
    // Official CircuitSpecs displayed alongside legend
    assert!(zoom_screen.contains("4.00 km (4005 m)"));
    assert!(zoom_screen.contains("14 (9 L / 5 R)"));
    assert!(zoom_screen.contains("876 m"));
    assert!(zoom_screen.contains("12 m"));
}

#[test]
fn braille_circuit_strips_turn_number_circles_and_numerals_while_keeping_track_and_markers() {
    let theme = TuiTheme::new(ColorMode::TrueColor);
    // 80x40 dark-matted circuit image:
    // - Top half (y=8): clean `#a0a0a0` main track + red `FL` badge + white `S` Speed Trap
    // - Bottom half (y=24..36): isolated `#444444` turn-number circle with `#c6c6c6` numeral inside
    let mut rgb = RgbImage::from_pixel(80, 40, Rgb([24, 26, 32]));

    // Track line on top half
    for x in 10..70 {
        for dy in 0..3 {
            rgb.put_pixel(x, 7 + dy, Rgb([160, 160, 160]));
        }
    }
    // Red FL marker & White Speed Trap on top half
    for dy in 0..3 {
        for dx in 0..4 {
            rgb.put_pixel(16 + dx, 7 + dy, Rgb([235, 30, 30]));
            rgb.put_pixel(60 + dx, 7 + dy, Rgb([246, 246, 246]));
        }
    }

    // Solid `#444444` turn-number circle (radius 6) centered at (40, 30) in bottom half
    for y in 23..=37_u32 {
        for x in 33..=47_u32 {
            let dx = i32::try_from(x).expect("x") - 40;
            let dy = i32::try_from(y).expect("y") - 30;
            if dx * dx + dy * dy <= 36 {
                rgb.put_pixel(x, y, Rgb([68, 68, 68]));
            }
        }
    }
    // Tiny `#c6c6c6` turn numeral stroke inside the `#444444` circle
    for y in 27..=33_u32 {
        rgb.put_pixel(40, y, Rgb([198, 198, 198]));
    }

    let dyn_img = DynamicImage::ImageRgb8(rgb);
    let lines = render_braille_circuit(&dyn_img, Rect::new(0, 0, 40, 10), theme);
    assert_eq!(lines.len(), 10);

    // Top rows must contain track Braille, red FL marker, and white Speed Trap marker
    let top_has_braille = lines[..5].iter().any(|l| {
        l.spans.iter().any(|s| {
            s.content
                .chars()
                .any(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
        })
    });
    let top_has_red = lines[..5].iter().any(|l| {
        l.spans
            .iter()
            .any(|s| s.style.fg == Some(Color::Rgb(235, 38, 32)))
    });
    let top_has_white = lines[..5].iter().any(|l| {
        l.spans
            .iter()
            .any(|s| s.style.fg == Some(Color::Rgb(245, 245, 245)))
    });
    assert!(top_has_braille);
    assert!(top_has_red);
    assert!(top_has_white);

    // Bottom rows (which ONLY contained the `#444444` turn circle + `#c6c6c6` numeral) must be blank!
    let bottom_has_any_braille = lines[5..].iter().any(|l| {
        l.spans.iter().any(|s| {
            s.content
                .chars()
                .any(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
        })
    });
    assert!(!bottom_has_any_braille);
}

#[test]
fn groups_non_classified_riders_in_session_classification_with_dimmed_rows_and_mapped_selection() {
    let mut cls = sample_q1_2027_classification();
    let make_row = |pos, num, name: &str, status: &str| ClassificationRow {
        position: pos,
        rider_number: Some(num),
        rider_name: name.to_owned(),
        country_iso: Some("ES".to_owned()),
        flag_emoji: Some("🇪🇸".to_owned()),
        team_name: Some("MotoGP Team".to_owned()),
        constructor_name: Some("Ducati".to_owned()),
        time_or_best_lap: pos.map(|_| "1'29.100".to_owned()),
        gap_first: None,
        total_laps: Some(11),
        speed_kmh: None,
        points: None,
        status: Some(status.to_owned()),
        color: None,
    };
    // Interleaved statuses must be ordered strictly DNF -> NC -> DNS -> DSQ
    cls.rows = vec![
        make_row(Some(1), 93, "Marc Marquez", "CL"),
        make_row(None, 73, "Alex Marquez", "DSQ"),
        make_row(None, 42, "Alex Rins", "NC"),
        make_row(None, 20, "Fabio Quartararo", "DNF"),
        make_row(None, 36, "Joan Mir", "DNS"),
    ];

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: false,
        initial_route: Route::SessionClassification {
            session_query: "RAC".to_owned(),
            event_query: Some("THA".to_owned()),
            season: Some(SeasonYear::new(2027)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.session_classification = Some(cls);
    app.session_table.select(Some(1));

    let session_screen = render_to_string(&mut app, 132, 36);
    // Flush-left right against left border (`│DNF — Did Not Finish`), ordered DNF -> NC -> DNS -> DSQ
    let pos_did_not_finish = session_screen
        .find("│DNF — Did Not Finish ─")
        .expect("flush-left DNF header");
    let pos_not_classified = session_screen
        .find("│NC — Not Classified ─")
        .expect("flush-left NC header");
    let pos_did_not_start = session_screen
        .find("│DNS — Did Not Start ─")
        .expect("flush-left DNS header");
    let pos_disqualified = session_screen
        .find("│DSQ — Disqualified ─")
        .expect("flush-left DSQ header");
    assert!(
        pos_did_not_finish < pos_not_classified
            && pos_not_classified < pos_did_not_start
            && pos_did_not_start < pos_disqualified
    );
    // Blank spacer row sits immediately above `│DNF — Did Not Finish`
    let lines: Vec<&str> = session_screen.lines().collect();
    let dnf_line_idx = lines
        .iter()
        .position(|l| l.contains("│DNF — Did Not Finish"))
        .expect("DNF line index");
    let spacer_before_dnf = lines[dnf_line_idx - 1];
    assert!(!spacer_before_dnf.contains("Marc Marquez"));
    assert!(session_screen.contains("#20"));

    let backend = TestBackend::new(132, 34);
    let Ok(mut terminal) = Terminal::new(backend);
    let _ = terminal.draw(|frame| render(frame, &mut app));
    let buf = terminal.backend().buffer();
    let nc_dimmed = (0..buf.area.height)
        .find_map(|y| {
            let row: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            row.find("Alex Rins").map(|byte_idx| {
                let x = u16::try_from(row[..byte_idx].chars().count()).expect("x fits u16");
                buf[(x, y)].modifier.contains(Modifier::DIM)
            })
        })
        .expect("Alex Rins row found");
    assert!(nc_dimmed);
}

#[test]
fn groups_non_classified_riders_in_live_timing_with_localized_headers() {
    let mut live_app = TuiApp::new(TuiOptions {
        locale: Locale::Fr,
        show_images: false,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    let mut snap = sample_live_snapshot();
    snap.riders.push(LiveRiderRow {
        position: None,
        rider_number: "63".to_owned(),
        rider_name: "Francesco BAGNAIA".to_owned(),
        nation: Some("ITA".to_owned()),
        flag_emoji: Some("🇮🇹".to_owned()),
        team_name: Some("Ducati Lenovo Team".to_owned()),
        bike_name: Some("Ducati".to_owned()),
        best_lap: None,
        best_lap_num: None,
        last_lap: None,
        laps: Some(0),
        gap_first: None,
        gap_prev: None,
        status: Some("NC".to_owned()),
        track_status: Some("B".to_owned()),
        on_pit: true,
        color: None,
    });
    live_app.live = Some(snap);
    live_app.live_table.select(Some(2));
    let live_screen = render_to_string(&mut live_app, 132, 34);
    assert!(live_screen.contains("│NC — Non classé ─"));
    // Scroll Details & Visuals down to verify selected NC rider #63 appears in the scrollable panel
    let _ = live_app.apply_command(TuiCommand::ScrollDetailsDown);
    let _ = live_app.apply_command(TuiCommand::ScrollDetailsDown);
    let scrolled_screen = render_to_string(&mut live_app, 132, 34);
    assert!(scrolled_screen.contains("#63"));
}

#[test]
fn stepping_season_clears_stale_single_category_list_so_calendar_event_can_cycle_categories() {
    use gpterm_api::CategoryUuid;
    use gpterm_core::domain::Category;

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Calendar {
            season: Some(SeasonYear::new(2027)),
            include_tests: false,
        },
        ..TuiOptions::default()
    });
    app.seasons = vec![
        Season {
            id: gpterm_api::SeasonUuid::new("s-2027"),
            year: SeasonYear::new(2027),
            is_current: true,
        },
        Season {
            id: gpterm_api::SeasonUuid::new("s-2026"),
            year: SeasonYear::new(2026),
            is_current: false,
        },
    ];
    // Simulate startup on 2027 where upstream API only returned MotoGP™
    app.categories = vec![Category {
        id: CategoryUuid::new("cat-mgp"),
        name: "MotoGP™".to_owned(),
        legacy_id: Some(3),
    }];

    // Step to 2026 -> stale 2027 category list MUST be cleared immediately
    assert!(app.apply_command(TuiCommand::PrevSeason));
    assert_eq!(app.selected_season, Some(SeasonYear::new(2026)));
    assert!(app.categories.is_empty());

    // Enter a 2026 Grand Prix and press `c` -> cycles cleanly to Moto2 even before reload finishes
    app.calendar_drill = CalendarDrill::Event {
        event_query: Some("THA".to_owned()),
    };
    assert!(app.apply_command(TuiCommand::CycleCategory));
    assert_eq!(app.selected_category, "moto2");
    assert!(app.apply_command(TuiCommand::CycleCategory));
    assert_eq!(app.selected_category, "moto3");
}

#[test]
fn scrolls_smoothly_without_full_screen_clear_and_supports_ctrl_l_manual_redraw() {
    let ctrl_l = KeyEvent::new_with_kind(
        KeyCode::Char('l'),
        KeyModifiers::CONTROL,
        KeyEventKind::Press,
    );
    let dev_key =
        KeyEvent::new_with_kind(KeyCode::Char('D'), KeyModifiers::SHIFT, KeyEventKind::Press);
    assert_eq!(
        map_key_event(ctrl_l, false, false),
        Some(TuiCommand::ForceRedraw)
    );
    assert_eq!(
        map_key_event(dev_key, false, false),
        Some(TuiCommand::ToggleDevMode)
    );

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        emoji_flags: true,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.live = Some(sample_live_snapshot());
    app.live_table.select(Some(0));
    let _ = app.take_needs_clear();

    // Moving rows and scrolling Details & Visuals stay incremental (zero screen flash)
    assert!(!app.apply_command(TuiCommand::MoveDown));
    assert_eq!(app.live_table.selected(), Some(1));
    assert!(!app.take_needs_clear());

    // After render populates `details_max_scroll`, scrolling Details & Visuals also avoids clears
    app.details_max_scroll = 10;
    assert!(!app.apply_command(TuiCommand::ScrollDetailsDown));
    assert!(app.details_scroll > 0);
    assert!(!app.take_needs_clear());

    // Explicit `Ctrl+L` forces a full synchronized terminal clear
    assert!(!app.apply_command(TuiCommand::ForceRedraw));
    assert!(app.take_needs_clear());

    // Toggling Developer Mode (`D`) on text terminals stays incremental (no full-screen clear)
    // while marking the UI dirty for redraw
    let _ = app.take_needs_redraw();
    assert!(!app.apply_command(TuiCommand::ToggleDevMode));
    assert!(app.dev_mode);
    assert!(app.take_needs_redraw());
    assert!(!app.take_needs_clear());
}

#[test]
fn updates_incrementally_without_full_clear_across_tabs_popups_seasons_and_dirty_flag() {
    use chrono::TimeZone;

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.live = Some(sample_live_snapshot());
    app.live_table.select(Some(0));
    app.seasons = vec![
        Season {
            id: gpterm_api::SeasonUuid::new("s-2026"),
            year: SeasonYear::new(2026),
            is_current: true,
        },
        Season {
            id: gpterm_api::SeasonUuid::new("s-2025"),
            year: SeasonYear::new(2025),
            is_current: false,
        },
    ];
    app.calendar_events = vec![sample_event_detail_2027().event];
    app.calendar_table.select(Some(0));

    // First frame starts dirty, then clears cleanly
    assert!(app.take_needs_redraw());
    assert!(!app.take_needs_redraw());

    // No-op navigation at row 0 must NOT mark the frame dirty
    assert!(!app.apply_command(TuiCommand::MoveUp));
    assert!(!app.take_needs_redraw());

    // All normal UI transitions on text-only terminals stay strictly incremental (zero `\x1b[2J`)
    for cmd in [
        TuiCommand::ToggleHelp,
        TuiCommand::ToggleHelp,
        TuiCommand::ToggleDevMode,
        TuiCommand::ToggleDevMode,
        TuiCommand::ToggleLocale,
        TuiCommand::SelectTab(Tab::Calendar),
        TuiCommand::PrevSeason,
        TuiCommand::ToggleTests,
        TuiCommand::SelectTab(Tab::Standings),
        TuiCommand::NextSubTab,
    ] {
        let _ = app.apply_command(cmd);
        assert!(
            app.take_needs_redraw(),
            "expected dirty flag on command {cmd:?}"
        );
        assert!(
            !app.take_needs_clear(),
            "unexpected full-screen clear on text terminal for {cmd:?}"
        );
    }

    // Previous calendar rows stay visible while fetching the next season (no blank flash)
    assert!(!app.calendar_events.is_empty());

    // Countdown ticks strictly once per second on Live, never on non-Live tabs
    app.now_override = Some(
        Utc.with_ymd_and_hms(2026, 12, 2, 10, 0, 5)
            .single()
            .expect("utc"),
    );
    assert_eq!(app.next_countdown_second(0), None);
    let _ = app.apply_command(TuiCommand::SelectTab(Tab::Live));
    let t1 = app.next_countdown_second(0).expect("live countdown tick");
    assert_eq!(app.next_countdown_second(t1), None);

    // Native HD graphics terminals (`use_braille_circuits = false`) still clear overlays cleanly
    // when toggling popups or switching tabs so Sixel/Kitty/iTerm2 bitmaps never linger
    app.use_braille_circuits = false;
    let _ = app.apply_command(TuiCommand::ToggleHelp);
    assert!(app.take_needs_clear());
    let _ = app.apply_command(TuiCommand::ToggleHelp);
    assert!(app.take_needs_clear());
}

#[test]
fn renders_dev_console_slim_left_right_scrollbars_and_ascii_details_tags() {
    use gpterm_core::{RequestSource, RequestTrace};

    let mut detail = sample_event_detail_2027();
    detail.sessions.push(SessionSummary {
        id: SessionUuid::new("rac-2027"),
        short_label: "RAC".to_owned(),
        raw_type: "RAC".to_owned(),
        number: None,
        kind: SessionKind::Race,
        status: Some("FINISHED".to_owned()),
        date: None,
        broadcast_start_iso: Some("2027-02-28T15:00:00+0700".to_owned()),
        conditions: None,
        weather: Some(sample_weather()),
        qualifying_cutoff: None,
        grid_target: None,
    });
    // Add enough sessions so the left table overflows at height 26
    for idx in 1..=20_u32 {
        detail.sessions.push(SessionSummary {
            id: SessionUuid::new(format!("fp-{idx}")),
            short_label: format!("FP{idx}"),
            raw_type: "FP".to_owned(),
            number: Some(idx),
            kind: SessionKind::FreePractice,
            status: Some("FINISHED".to_owned()),
            date: None,
            broadcast_start_iso: None,
            conditions: None,
            weather: None,
            qualifying_cutoff: None,
            grid_target: None,
        });
    }
    detail.starting_grid = (1..=18_u32)
        .map(|pos| GridEntry {
            position: pos,
            rider_name: format!("Grid Rider {pos:02}"),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            team_name: Some("MotoGP Team".to_owned()),
            qualifying_time: None,
            color: None,
        })
        .collect();

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        emoji_flags: true,
        show_images: false,
        dev_mode: true,
        initial_route: Route::EventDetail {
            event_query: Some("THA".to_owned()),
            season: Some(SeasonYear::new(2027)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.event_detail = Some(detail);
    app.event_sessions_table.select(Some(2));
    app.request_traces = vec![
        RequestTrace {
            timestamp: "14:22:01".to_owned(),
            method: "GET".to_owned(),
            endpoint: "/motogp/v1/results/seasons".to_owned(),
            source: RequestSource::CacheHit,
            status_label: "CACHE".to_owned(),
            duration_ms: 1,
            detail: None,
        },
        RequestTrace {
            timestamp: "14:22:02".to_owned(),
            method: "GET".to_owned(),
            endpoint: "/motogp/v1/results/sessions?eventUuid=ev-2027".to_owned(),
            source: RequestSource::HttpOk,
            status_label: "HTTP 200".to_owned(),
            duration_ms: 84,
            detail: None,
        },
    ];

    let screen = render_to_string(&mut app, 128, 34);
    // Developer Mode header badge and bottom drawer
    assert!(screen.contains("• DEV"));
    assert!(screen.contains("Developer Mode"));
    assert!(screen.contains("[CACHE]"));
    assert!(screen.contains("[HTTP 200]"));
    assert!(screen.contains("/motogp/v1/results/seasons"));
    assert!(screen.contains("/motogp/v1/results/sessions?eventUuid=ev-2027"));
    // Slim border scrollbars (`┃`) appear on BOTH left table and right Details panel without arrows
    let lines: Vec<&str> = screen.lines().collect();
    let has_left_and_right_thumbs = lines.iter().any(|line| line.matches('┃').count() >= 2);
    assert!(
        has_left_and_right_thumbs,
        "expected slim `┃` scrollbar thumbs on both left and right panel borders"
    );
    assert!(!screen.contains('▲'));
    assert!(!screen.contains('▼'));

    // Scroll Details & Visuals to reveal starting grid and verify emoji flags are restored
    // (protected against ghost letters by FlagSafeBackend) while `--ascii-flags` uses `[ES]`.
    for _ in 0..4 {
        let _ = app.apply_command(TuiCommand::ScrollDetailsDown);
    }
    let scrolled = render_to_string(&mut app, 128, 34);
    assert!(scrolled.contains("🇪🇸") && scrolled.contains("Grid Rider 01"));
    app.emoji_flags = false;
    let scrolled_ascii = render_to_string(&mut app, 128, 34);
    assert!(scrolled_ascii.contains("[ES] Grid Rider 01"));
}

#[test]
fn flag_safe_backend_wipes_only_dirty_flag_rows_without_full_screen_clear() {
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    use gpterm_tui::FlagSafeBackend;
    use ratatui::layout::Size;
    use ratatui::text::Line;
    use ratatui::widgets::Paragraph;

    #[derive(Clone, Default)]
    struct SharedBuf(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedBuf {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("buf lock").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let sink = SharedBuf::default();
    let backend = FlagSafeBackend::with_fixed_size(sink.clone(), Size::new(40, 4));
    let mut terminal = Terminal::new(backend).expect("terminal");

    // Frame 1: draw a table with flag emojis on rows 1 and 2
    terminal
        .draw(|f| {
            let lines = vec![
                Line::from("HEADER"),
                Line::from("│ 🇪🇸 Rider One          │"),
                Line::from("│ 🇫🇷 Rider Two          │"),
                Line::from("FOOTER"),
            ];
            f.render_widget(Paragraph::new(lines), f.area());
        })
        .expect("frame 1");
    sink.0.lock().expect("buf").clear();

    // Frame 2: blank separator row moves onto row 1 (which previously held `🇪🇸`)
    terminal
        .draw(|f| {
            let lines = vec![
                Line::from("HEADER"),
                Line::from("│                       │"),
                Line::from("│ 🇫🇷 Rider Two          │"),
                Line::from("FOOTER"),
            ];
            f.render_widget(Paragraph::new(lines), f.area());
        })
        .expect("frame 2");
    let frame2 = String::from_utf8(sink.0.lock().expect("buf").clone()).expect("utf8 ansi");
    // Must wipe ONLY the dirty flag row with `\x1b[2K` inside DEC Mode 2026, NEVER full `\x1b[2J`
    assert!(
        frame2.contains("\x1b[2K"),
        "expected line clear on dirty flag row"
    );
    assert!(frame2.contains("\x1b[?2026h"));
    assert!(frame2.contains("\x1b[?2026l"));
    assert!(
        !frame2.contains("\x1b[2J"),
        "scroll must never issue a full-screen clear"
    );
    // Preserved border on row 1 must be replayed intact
    assert!(frame2.contains('│'));

    sink.0.lock().expect("buf").clear();

    // Frame 3: updating a non-flag row (`HEADER` -> `HDR-02`) stays pure incremental (no `\x1b[2K`)
    terminal
        .draw(|f| {
            let lines = vec![
                Line::from("HDR-02"),
                Line::from("│                       │"),
                Line::from("│ 🇫🇷 Rider Two          │"),
                Line::from("FOOTER"),
            ];
            f.render_widget(Paragraph::new(lines), f.area());
        })
        .expect("frame 3");
    let frame3 = String::from_utf8(sink.0.lock().expect("buf").clone()).expect("utf8 ansi");
    assert!(
        !frame3.contains("\x1b[2K"),
        "non-flag row updates must not emit line clears"
    );
    assert!(!frame3.contains("\x1b[2J"));
    assert!(frame3.contains("HDR-02"));
}

#[test]
fn renders_quadrant_photos_with_head_crop_and_fullscreen_zoom_for_riders_and_teams() {
    use gpterm_tui::{ColorMode, PhotoCrop, TuiTheme, render_quadrant_image};
    use image::{DynamicImage, Rgb, RgbImage};
    use ratatui::layout::Rect;
    use ratatui::style::Color;

    // Build a vertical portrait (80×140): dark matte margins, bright red upper head/helmet,
    // vivid blue lower torso/suit.
    let mut portrait = RgbImage::from_pixel(80, 140, Rgb([24, 26, 32]));
    for y in 12..66 {
        for x in 20..60 {
            portrait.put_pixel(x, y, Rgb([225, 30, 30]));
        }
    }
    for y in 90..136 {
        for x in 14..66 {
            portrait.put_pixel(x, y, Rgb([20, 70, 220]));
        }
    }
    let portrait_img = DynamicImage::ImageRgb8(portrait);
    let theme = TuiTheme::new(ColorMode::TrueColor);

    let has_color = |lines: &[ratatui::text::Line<'_>], pred: fn(u8, u8, u8) -> bool| {
        lines.iter().any(|l| {
            l.spans.iter().any(|s| {
                matches!(s.style.fg, Some(Color::Rgb(r, g, b)) if pred(r, g, b))
                    || matches!(s.style.bg, Some(Color::Rgb(r, g, b)) if pred(r, g, b))
            })
        })
    };
    let is_red = |r: u8, g: u8, _: u8| r > 160 && g < 80;
    let is_blue = |r: u8, _: u8, b: u8| b > 160 && r < 80;

    // HeadAndShoulders crop must focus on the red upper region (excluding the lower blue suit)
    let cropped = render_quadrant_image(
        &portrait_img,
        Rect::new(0, 0, 24, 10),
        theme,
        PhotoCrop::HeadAndShoulders,
    );
    assert!(
        has_color(&cropped, is_red),
        "head crop must show upper region"
    );
    assert!(!has_color(&cropped, is_blue), "head crop omits lower torso");

    // Full crop includes both red top and blue bottom (used in `z` fullscreen zoom)
    let full = render_quadrant_image(
        &portrait_img,
        Rect::new(0, 0, 24, 14),
        theme,
        PhotoCrop::Full,
    );
    assert!(
        has_color(&full, is_blue),
        "full crop preserves full portrait"
    );
}

#[test]
fn renders_dual_color_braille_photos_with_transparent_silhouette_and_head_crop() {
    use gpterm_tui::{ColorMode, PhotoCrop, TuiTheme, render_braille_photo};
    use image::{DynamicImage, Rgb, RgbImage};
    use ratatui::layout::Rect;
    use ratatui::style::Color;

    // Vertical portrait (80×140): dark matte margins, high-contrast red/white helmet top,
    // vivid blue lower suit.
    let mut portrait = RgbImage::from_pixel(80, 140, Rgb([24, 26, 32]));
    for y in 12..66 {
        for x in 20..60 {
            let color = if (x + y) % 8 < 4 {
                Rgb([235, 40, 40])
            } else {
                Rgb([245, 245, 245])
            };
            portrait.put_pixel(x, y, color);
        }
    }
    for y in 90..136 {
        for x in 14..66 {
            portrait.put_pixel(x, y, Rgb([20, 70, 220]));
        }
    }
    let portrait_img = DynamicImage::ImageRgb8(portrait);
    let theme = TuiTheme::new(ColorMode::TrueColor);

    let cropped = render_braille_photo(
        &portrait_img,
        Rect::new(0, 0, 24, 10),
        theme,
        PhotoCrop::HeadAndShoulders,
    );
    let is_braille = |s: &str| s.chars().any(|c| ('\u{2801}'..='\u{28FF}').contains(&c));

    // Must emit dual-color Braille glyphs (`fg` + `bg`) on contrasted interior cells
    let has_dual_color_braille = cropped.iter().any(|l| {
        l.spans.iter().any(|s| {
            is_braille(&s.content)
                && matches!(s.style.fg, Some(Color::Rgb(..)))
                && matches!(s.style.bg, Some(Color::Rgb(..)))
        })
    });
    assert!(
        has_dual_color_braille,
        "expected dual-color 2×4 Braille cells on interior contrast regions"
    );

    // Silhouette boundary cells against normalized DARK_MATTE keep transparent `Color::Reset` bg
    let has_transparent_silhouette = cropped.iter().any(|l| {
        l.spans.iter().any(|s| {
            is_braille(&s.content)
                && matches!(s.style.fg, Some(Color::Rgb(..)))
                && s.style.bg == Some(Color::Reset)
        })
    });
    assert!(
        has_transparent_silhouette,
        "expected transparent cutout silhouette Braille edges"
    );

    // Head crop omits lower blue suit; full crop includes it
    let has_blue = |lines: &[ratatui::text::Line<'_>]| {
        lines.iter().any(|l| {
            l.spans.iter().any(|s| {
                matches!(s.style.fg, Some(Color::Rgb(r, _, b)) if b > 160 && r < 80)
                    || matches!(s.style.bg, Some(Color::Rgb(r, _, b)) if b > 160 && r < 80)
            })
        })
    };
    assert!(!has_blue(&cropped), "head crop must omit lower suit");
    let full = render_braille_photo(
        &portrait_img,
        Rect::new(0, 0, 24, 14),
        theme,
        PhotoCrop::Full,
    );
    assert!(has_blue(&full), "full crop must include lower suit");

    // Monochrome fallback renders stippled Braille over transparent background
    let mono = render_braille_photo(
        &portrait_img,
        Rect::new(0, 0, 24, 10),
        TuiTheme::new(ColorMode::Monochrome),
        PhotoCrop::HeadAndShoulders,
    );
    assert!(
        mono.iter()
            .any(|l| l.spans.iter().any(|s| is_braille(&s.content)))
    );
}

#[test]
fn zooms_rider_portrait_and_team_photo_fullscreen() {
    use gpterm_core::domain::{RiderProfile, TeamProfile};
    use image::{DynamicImage, Rgb, RgbImage};

    let portrait_img = DynamicImage::ImageRgb8(RgbImage::from_pixel(80, 120, Rgb([210, 40, 40])));

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: true,
        dev_mode: true,
        initial_route: Route::Riders {
            season: Some(SeasonYear::new(2025)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    let rider_url = "https://resources.motogp.pulselive.com/riders/93.png".to_owned();
    app.raw_images
        .insert(rider_url.clone(), portrait_img.clone());
    app.riders = vec![RiderProfile {
        id: Some(gpterm_api::RiderUuid::new("r-93")),
        legacy_id: Some(8093),
        full_name: "Marc Marquez".to_owned(),
        number: Some(93),
        country_iso: Some("ES".to_owned()),
        flag_emoji: Some("🇪🇸".to_owned()),
        flag_url: None,
        team_name: Some("Ducati Lenovo Team".to_owned()),
        constructor_name: Some("Ducati".to_owned()),
        category_name: Some("MotoGP™".to_owned()),
        portrait_url: Some(rider_url.clone()),
        color: None,
    }];
    app.riders_table.select(Some(0));

    // 1. On text-only terminals (`use_braille_circuits = true`, e.g., COSMIC Terminal):
    // Riders & Teams keep dual-color 2×4 Braille photo rendering, `(z) Zoom  (o) Open HD`,
    // `z` fullscreen zoom, `o` OS HD viewer, and Dev Mode protocol display.
    app.use_braille_circuits = true;
    app.graphics_protocol = "Text (Braille circuits)";
    let text_riders_screen = render_to_string(&mut app, 128, 30);
    assert!(text_riders_screen.contains("(z) Zoom"));
    assert!(text_riders_screen.contains("(o) Open HD"));
    assert!(text_riders_screen.contains("Graphics: Text (Braille circuits)"));
    assert!(text_riders_screen.contains("z Zoom  o Photo"));
    assert!(app.has_zoomable_circuit());
    assert_eq!(app.openable_visual_url(), Some(rider_url.as_str()));

    let _ = app.apply_command(TuiCommand::ToggleCircuitZoom);
    assert!(app.show_circuit_zoom);
    let zoom_screen = render_to_string(&mut app, 128, 30);
    assert!(zoom_screen.contains("Marc Marquez — Fullscreen View (z / Esc to close)"));
    assert!(zoom_screen.contains("Ducati Lenovo Team • Ducati"));
    let _ = app.apply_command(TuiCommand::ToggleCircuitZoom);

    // 2. On graphics-capable terminals (`use_braille_circuits = false`, Kitty/Sixel/iTerm2):
    // Riders & Teams render inline HD photos with `Graphics: Kitty HD` in Dev Mode.
    app.use_braille_circuits = false;
    app.graphics_protocol = "Kitty HD";
    let riders_screen = render_to_string(&mut app, 128, 30);
    assert!(riders_screen.contains("(z) Zoom"));
    assert!(riders_screen.contains("(o) Open HD"));
    assert!(riders_screen.contains("Graphics: Kitty HD"));
    assert!(app.has_zoomable_circuit());

    // 3. Verify Tab::Teams supports Braille + `z` fullscreen zoom + `o` OS HD viewer
    app.use_braille_circuits = true;
    app.active_tab = Tab::Teams;
    let team_url = "https://resources.motogp.pulselive.com/teams/ducati.png".to_owned();
    app.raw_images.insert(team_url.clone(), portrait_img);
    app.teams = vec![TeamProfile {
        id: Some(gpterm_api::TeamUuid::new("t-duc")),
        legacy_id: Some(25),
        name: "Ducati Lenovo Team".to_owned(),
        constructor_name: Some("Ducati".to_owned()),
        team_type: Some("Factory".to_owned()),
        picture_url: Some(team_url.clone()),
        color: None,
        rider_names: vec!["Marc Marquez".to_owned()],
    }];
    app.teams_table.select(Some(0));
    assert!(app.has_zoomable_circuit());
    let _ = app.apply_command(TuiCommand::ToggleCircuitZoom);
    let team_zoom_screen = render_to_string(&mut app, 128, 30);
    assert!(team_zoom_screen.contains("Ducati Lenovo Team — Fullscreen View (z / Esc to close)"));
    let _ = app.apply_command(TuiCommand::ToggleCircuitZoom);

    // 4. With `--no-images` (`show_images = false`), Teams displays clean official-color card + `[o]` hint
    app.show_images = false;
    let no_img_teams_screen = render_to_string(&mut app, 128, 30);
    assert!(no_img_teams_screen.contains("[o]"));
    assert_eq!(app.openable_visual_url(), Some(team_url.as_str()));
}

#[test]
fn flag_safe_backend_preserves_kitty_sixel_and_iterm2_graphics_without_line_wipes() {
    use gpterm_tui::FlagSafeBackend;
    use ratatui::layout::Size;
    use ratatui::text::Line;
    use ratatui::widgets::Paragraph;
    use std::io;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct SharedBuf(Arc<Mutex<Vec<u8>>>);
    impl io::Write for SharedBuf {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("buf").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    // Verify `o` maps to OpenVisualExternally both normally and inside zoom popup
    let o_key =
        KeyEvent::new_with_kind(KeyCode::Char('o'), KeyModifiers::NONE, KeyEventKind::Press);
    assert_eq!(
        map_key_event(o_key, false, false),
        Some(TuiCommand::OpenVisualExternally)
    );
    assert_eq!(
        map_key_event(o_key, false, true),
        Some(TuiCommand::OpenVisualExternally)
    );

    let sink = SharedBuf::default();
    let backend = FlagSafeBackend::with_fixed_size(sink.clone(), Size::new(40, 4));
    let mut terminal = Terminal::new(backend).expect("flag safe terminal");

    // Frame 1: Row 1 has a flag emoji on the left AND a Kitty image placeholder (`\u{10EEEE}`) on the right
    terminal
        .draw(|f| {
            let lines = vec![
                Line::from("HEADER"),
                Line::from("│ 🇪🇸 Marc Marquez   │ \u{10EEEE}\u{10EEEE} │"),
                Line::from("│ 🇫🇷 Fabio Quartar  │      │"),
                Line::from("FOOTER"),
            ];
            f.render_widget(Paragraph::new(lines), f.area());
        })
        .expect("frame 1");
    sink.0.lock().expect("buf").clear();

    // Frame 2: Scroll changes row 1 (which carries Kitty graphics) -> must NOT emit `\x1b[2K` on row 1
    terminal
        .draw(|f| {
            let lines = vec![
                Line::from("HEADER"),
                Line::from("│ 🇮🇹 Pecco Bagnaia  │ \u{10EEEE}\u{10EEEE} │"),
                Line::from("│ 🇫🇷 Fabio Quartar  │      │"),
                Line::from("FOOTER"),
            ];
            f.render_widget(Paragraph::new(lines), f.area());
        })
        .expect("frame 2");
    let frame2 = String::from_utf8(sink.0.lock().expect("buf").clone()).expect("utf8");
    assert!(
        !frame2.contains("\x1b[2K"),
        "rows carrying Kitty graphics placeholders must never be line-wiped"
    );

    // Frame 3: Sixel overlay (`\x1bP...`) drawn on row 0 -> subsequent flag updates must NOT wipe with `\x1b[2K`
    let sixel_sink = SharedBuf::default();
    let sixel_backend = FlagSafeBackend::with_fixed_size(sixel_sink.clone(), Size::new(40, 4));
    let mut sixel_terminal = Terminal::new(sixel_backend).expect("sixel terminal");
    sixel_terminal
        .draw(|f| {
            let buf = f.buffer_mut();
            if let Some(c) = buf.cell_mut((20, 0)) {
                c.set_symbol("\x1bPq#0;2;0;0;0\x1b\\");
            }
            if let Some(c) = buf.cell_mut((2, 1)) {
                c.set_symbol("🇪🇸");
            }
        })
        .expect("frame 3 sixel");
    sixel_sink.0.lock().expect("buf").clear();

    sixel_terminal
        .draw(|f| {
            let lines = vec![
                Line::from("TOP"),
                Line::from("│                   │"),
                Line::from("│ 🇫🇷 Fabio          │"),
                Line::from("FOOTER"),
            ];
            f.render_widget(Paragraph::new(lines), f.area());
        })
        .expect("frame 4 under sixel");
    let frame4 = String::from_utf8(sixel_sink.0.lock().expect("buf").clone()).expect("utf8");
    assert!(
        !frame4.contains("\x1b[2K"),
        "active Sixel/iTerm2 pixel overlay must suppress line wipes"
    );
}

#[test]
fn scrolls_overflowing_details_panel_to_reveal_full_starting_grid_and_resets_on_selection_change() {
    let pgdn = KeyEvent::new_with_kind(KeyCode::PageDown, KeyModifiers::NONE, KeyEventKind::Press);
    let pgup = KeyEvent::new_with_kind(KeyCode::PageUp, KeyModifiers::NONE, KeyEventKind::Press);
    let shift_j =
        KeyEvent::new_with_kind(KeyCode::Char('J'), KeyModifiers::SHIFT, KeyEventKind::Press);
    let shift_k =
        KeyEvent::new_with_kind(KeyCode::Char('K'), KeyModifiers::SHIFT, KeyEventKind::Press);
    assert_eq!(
        map_key_event(pgdn, false, false),
        Some(TuiCommand::ScrollDetailsDown)
    );
    assert_eq!(
        map_key_event(pgup, false, false),
        Some(TuiCommand::ScrollDetailsUp)
    );
    assert_eq!(
        map_key_event(shift_j, false, false),
        Some(TuiCommand::ScrollDetailsDown)
    );
    assert_eq!(
        map_key_event(shift_k, false, false),
        Some(TuiCommand::ScrollDetailsUp)
    );

    let mut detail = sample_event_detail_2027();
    detail.sessions.push(SessionSummary {
        id: SessionUuid::new("rac-2027"),
        short_label: "RAC".to_owned(),
        raw_type: "RAC".to_owned(),
        number: None,
        kind: SessionKind::Race,
        status: Some("FINISHED".to_owned()),
        date: None,
        broadcast_start_iso: Some("2027-02-28T15:00:00+0700".to_owned()),
        conditions: None,
        weather: Some(sample_weather()),
        qualifying_cutoff: None,
        grid_target: None,
    });
    detail.starting_grid = (1..=22_u32)
        .map(|pos| GridEntry {
            position: pos,
            rider_name: format!("Grid Rider {pos:02}"),
            country_iso: Some("ES".to_owned()),
            flag_emoji: Some("🇪🇸".to_owned()),
            team_name: Some("MotoGP Team".to_owned()),
            qualifying_time: None,
            color: None,
        })
        .collect();

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: false,
        initial_route: Route::EventDetail {
            event_query: Some("THA".to_owned()),
            season: Some(SeasonYear::new(2027)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.event_detail = Some(detail);
    app.event_sessions_table.select(Some(2));

    let top_screen = render_to_string(&mut app, 128, 30);
    assert!(app.details_max_scroll > 0);
    assert!(top_screen.contains("↓ PgDn / J"));
    assert!(!top_screen.contains("Grid Rider 22"));

    for _ in 0..15 {
        let _ = app.apply_command(TuiCommand::ScrollDetailsDown);
    }
    let bottom_screen = render_to_string(&mut app, 128, 30);
    assert!(bottom_screen.contains("Grid Rider 22"));
    assert!(bottom_screen.contains("↑ PgUp / K"));

    // Changing selected session resets scroll back to top
    let _ = app.apply_command(TuiCommand::MoveUp);
    assert_eq!(app.details_scroll, 0);
}

#[test]
fn mouse_clicks_select_live_rows_wheel_scrolls_and_footer_actions() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let mouse = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    let mut snap = sample_live_snapshot();
    snap.riders.push(LiveRiderRow {
        position: None,
        rider_number: "99".to_owned(),
        rider_name: "Test Nc Rider".to_owned(),
        nation: Some("IT".to_owned()),
        flag_emoji: Some("🇮🇹".to_owned()),
        team_name: Some("Test Team".to_owned()),
        bike_name: Some("Ducati".to_owned()),
        best_lap: None,
        best_lap_num: None,
        last_lap: None,
        gap_first: None,
        gap_prev: None,
        laps: Some(0),
        on_pit: false,
        status: Some("NC".to_owned()),
        track_status: None,
        color: None,
    });
    snap.circuit_asset_url =
        Some("https://resources.motogp.pulselive.com/circuits/val.svg".to_owned());
    app.live = Some(snap);
    app.live_table.select(Some(0));

    let screen = render_to_string(&mut app, 128, 32);

    // Live table data starts at y = 3 (header) + 4 (banner) + 2 (table border+hdr) = 9
    // Visual rows: 0 -> rider 0, 1 -> rider 1, 2 -> blank spacer, 3 -> NC header, 4 -> rider 2 (NC)
    let table_first_row_y = 9_u16;
    let _ = app.apply_mouse_event(mouse(
        MouseEventKind::Down(MouseButton::Left),
        10,
        table_first_row_y + 1,
    ));
    assert_eq!(app.live_table.selected(), Some(1));

    // Clicking blank spacer (visual 2) must not change selection; clicking NC rider (visual 4) selects logical 2
    let _ = app.apply_mouse_event(mouse(
        MouseEventKind::Down(MouseButton::Left),
        10,
        table_first_row_y + 2,
    ));
    assert_eq!(app.live_table.selected(), Some(1));
    let _ = app.apply_mouse_event(mouse(
        MouseEventKind::Down(MouseButton::Left),
        10,
        table_first_row_y + 4,
    ));
    assert_eq!(app.live_table.selected(), Some(2));

    // Wheel down over right Details & Visuals panel scrolls details, not the left table
    app.details_max_scroll = 12;
    let _ = app.apply_mouse_event(mouse(MouseEventKind::ScrollDown, 105, 18));
    assert!(app.details_scroll > 0);
    assert_eq!(app.live_table.selected(), Some(2));

    // Wheel up over left table moves selection up
    let _ = app.apply_mouse_event(mouse(MouseEventKind::ScrollUp, 20, 12));
    assert_eq!(app.live_table.selected(), Some(1));

    // Clicking "o HD" in the footer triggers `open_external == true`
    let footer_line = screen.lines().nth(30).expect("footer row");
    let o_byte = footer_line.find("o HD").expect("o HD footer");
    let o_col =
        u16::try_from(ratatui::text::Span::raw(&footer_line[..o_byte]).width()).expect("u16");
    let open_res = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), o_col, 30));
    assert!(open_res.open_external);

    // Clicking "? Help" opens Help popup; clicking outside closes it
    let help_byte = footer_line.find("? Help").expect("? Help footer");
    let help_col =
        u16::try_from(ratatui::text::Span::raw(&footer_line[..help_byte]).width()).expect("u16");
    let _ = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), help_col, 30));
    assert!(app.show_help);
    let _ = render_to_string(&mut app, 128, 32);
    let _ = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), 0, 0));
    assert!(!app.show_help);
}

#[test]
fn mouse_clicks_switch_tabs_subtabs_and_double_click_calendar_drill() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let mouse = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    let screen = render_to_string(&mut app, 128, 32);
    let header_line = screen.lines().nth(1).expect("header row");
    let standings_col = u16::try_from(
        header_line
            .find("2 Standings")
            .expect("Standings tab label"),
    )
    .expect("u16");

    // Clicking "2 Standings" tab switches to Standings
    let tab_res = app.apply_mouse_event(mouse(
        MouseEventKind::Down(MouseButton::Left),
        standings_col,
        1,
    ));
    assert!(tab_res.needs_fetch);
    assert_eq!(app.active_tab, Tab::Standings);

    // Clicking "BMW M Award" sub-tab selects StandingsKind::BmwAward directly
    let standings_screen = render_to_string(&mut app, 128, 32);
    let sub_line = standings_screen.lines().nth(4).expect("sub-tab row");
    let bmw_col = u16::try_from(sub_line.find("BMW M Award").expect("BMW sub-tab")).expect("u16");
    let sub_res = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), bmw_col, 4));
    assert!(sub_res.needs_fetch);
    assert_eq!(app.standings_kind, StandingsKind::BmwAward);

    // Calendar: single-click selects GP, double-click drills into Event, right-click goes Back
    app.active_tab = Tab::Calendar;
    app.calendar_drill = CalendarDrill::List;
    let ev1 = sample_event_detail_2027().event;
    let mut ev2 = ev1.clone();
    ev2.short_name = "ARG".to_owned();
    ev2.name = "Gran Premio de Argentina".to_owned();
    app.calendar_events = vec![ev1, ev2];
    app.calendar_table.select(Some(0));
    let _ = render_to_string(&mut app, 128, 32);

    // Row 1 (ARG) is at y = 3 (header) + 2 (table border+hdr) + 1 = 6
    let first_click = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), 15, 6));
    assert!(!first_click.needs_fetch);
    assert_eq!(app.calendar_table.selected(), Some(1));
    assert_eq!(app.calendar_drill, CalendarDrill::List);

    let second_click = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), 15, 6));
    assert!(second_click.needs_fetch);
    assert_eq!(
        app.calendar_drill,
        CalendarDrill::Event {
            event_query: Some("ARG".to_owned())
        }
    );

    // Right-click navigates back from Event -> List
    let _ = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Right), 15, 6));
    assert_eq!(app.calendar_drill, CalendarDrill::List);
}

#[test]
fn updates_osc22_pointer_shape_and_hover_highlights_only_on_target_change() {
    use crossterm::event::{MouseEvent, MouseEventKind};
    use gpterm_tui::{HitAction, PointerShape};

    assert_eq!(
        PointerShape::Default.osc22_bytes(),
        b"\x1b]22;default\x1b\\"
    );
    assert_eq!(
        PointerShape::Pointer.osc22_bytes(),
        b"\x1b]22;pointer\x1b\\"
    );

    let move_to = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Moved,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.live = Some(sample_live_snapshot());
    app.live_table.select(Some(0));

    let screen = render_to_string(&mut app, 128, 32);
    let _ = app.take_needs_redraw();
    let header_line = screen.lines().nth(1).expect("header row");
    let standings_byte = header_line.find("2 Standings").expect("Standings tab");
    let standings_col =
        u16::try_from(ratatui::text::Span::raw(&header_line[..standings_byte]).width())
            .expect("u16");

    // 1. Hovering "2 Standings" sets PointerShape::Pointer, highlights the tab, and marks dirty once
    let _ = app.apply_mouse_event(move_to(standings_col, 1));
    assert_eq!(app.pointer_shape, PointerShape::Pointer);
    assert_eq!(
        app.hovered_action,
        Some(HitAction::Command(TuiCommand::SelectTab(Tab::Standings)))
    );
    assert!(app.take_needs_redraw());

    // Moving within the same tab must NOT re-trigger redraw
    let _ = app.apply_mouse_event(move_to(standings_col + 2, 1));
    assert_eq!(app.pointer_shape, PointerShape::Pointer);
    assert!(!app.take_needs_redraw());

    // Rendered tab cell actually receives hover background pill styling
    let backend = TestBackend::new(128, 32);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal
        .draw(|frame| render(frame, &mut app))
        .expect("render");
    let cell = terminal
        .backend()
        .buffer()
        .cell((standings_col, 1))
        .expect("tab cell");
    assert_eq!(Some(cell.bg), app.theme.hover_item().bg);

    // 2. Hovering non-selected Live table row 1 (y = 10) tracks `SelectTableRow(1)`,
    // applies the subtle hover background tint without changing keyboard selection,
    // and moving horizontally within the same row does NOT re-dirty redraw.
    let _ = app.apply_mouse_event(move_to(10, 10));
    assert_eq!(app.pointer_shape, PointerShape::Pointer);
    assert_eq!(app.hovered_action, Some(HitAction::SelectTableRow(1)));
    assert_eq!(app.live_table.selected(), Some(0));
    assert!(app.take_needs_redraw());
    let _ = app.apply_mouse_event(move_to(14, 10));
    assert_eq!(app.pointer_shape, PointerShape::Pointer);
    assert!(!app.take_needs_redraw());

    terminal
        .draw(|frame| render(frame, &mut app))
        .expect("render hovered row");
    let row_cell = terminal
        .backend()
        .buffer()
        .cell((20, 10))
        .expect("hovered table cell");
    assert_eq!(Some(row_cell.bg), app.theme.hover_row().bg);

    // 3. Moving onto empty border/non-clickable area resets OS pointer and clears hover
    let _ = app.apply_mouse_event(move_to(0, 0));
    assert_eq!(app.pointer_shape, PointerShape::Default);
    assert_eq!(app.hovered_action, None);
    assert!(app.take_needs_redraw());
    let _ = app.apply_mouse_event(move_to(1, 0));
    assert!(!app.take_needs_redraw());
}

#[test]
fn maps_backspace_and_alt_left_to_nav_back_and_matches_fuzzy_names() {
    use gpterm_tui::names_match_fuzzy;

    assert_eq!(
        map_key_event(
            KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE),
            false,
            false
        ),
        Some(TuiCommand::NavBack)
    );
    assert_eq!(
        map_key_event(
            KeyEvent::new(KeyCode::Left, KeyModifiers::ALT),
            false,
            false
        ),
        Some(TuiCommand::NavBack)
    );
    assert_eq!(
        map_key_event(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            false,
            false
        ),
        Some(TuiCommand::Back)
    );

    assert!(names_match_fuzzy("Marc Marquez", "M. Marquez"));
    assert!(names_match_fuzzy("Nicolò Bulega", "Nicolo Bulega"));
    assert!(names_match_fuzzy(
        "Pertamina Enduro VR46 Racing Team",
        "Mooney VR46 Racing Team"
    ));
    assert!(!names_match_fuzzy("Fabio Quartararo", "Francesco Bagnaia"));
}

fn find_text_pos(screen: &str, needle: &str) -> Option<(u16, u16)> {
    screen.lines().enumerate().find_map(|(row, line)| {
        let byte_idx = line.find(needle)?;
        let col = ratatui::text::Span::raw(&line[..byte_idx]).width();
        Some((u16::try_from(col).ok()?, u16::try_from(row).ok()?))
    })
}

#[test]
#[allow(clippy::too_many_lines)]
fn cross_view_detail_links_navigate_and_pop_history_with_backspace_and_footer_button() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    use gpterm_tui::{NavTarget, PendingSelect, PointerShape};

    let click_at = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let right_click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Right),
        column: 20,
        row: 10,
        modifiers: KeyModifiers::NONE,
    };
    let move_to = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Moved,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.live = Some(sample_live_snapshot());
    app.live_table.select(Some(0));

    // 1. Live Details & Visuals renders clickable Event, Rider, and Team `↗` links
    let live_screen = render_to_string(&mut app, 132, 46);
    assert!(live_screen.contains("VALENCIA TEST ↗"));
    assert!(live_screen.contains("Marc MARQUEZ ↗"));
    assert!(live_screen.contains("Ducati Lenovo Team ↗"));
    assert!(!live_screen.contains("⌫ Back"));

    // Hovering the Event link switches cursor to Pointer and resolves NavTarget::CalendarEvent
    let (ev_col, ev_row) = find_text_pos(&live_screen, "VALENCIA TEST ↗").expect("event link");
    let _ = app.apply_mouse_event(move_to(ev_col + 1, ev_row));
    assert_eq!(app.pointer_shape, PointerShape::Pointer);
    assert!(matches!(
        app.hovered_nav_target(),
        Some(NavTarget::CalendarEvent { event_query, .. }) if event_query == "VC1"
    ));

    // Clicking Event jumps to Calendar -> Event Detail and records Live in navigation history
    assert!(
        app.apply_mouse_event(click_at(ev_col + 1, ev_row))
            .needs_fetch
    );
    assert_eq!(app.active_tab, Tab::Calendar);
    assert!(matches!(
        &app.calendar_drill,
        CalendarDrill::Event {
            event_query: Some(q)
        } if q == "VC1"
    ));
    assert!(app.can_nav_back());

    // Contextual footer now displays clickable `⌫ Back`
    let cal_screen = render_to_string(&mut app, 132, 36);
    assert!(cal_screen.contains("⌫ Back"));
    let (back_col, back_row) = find_text_pos(&cal_screen, "⌫ Back").expect("back button");
    let _ = app.apply_mouse_event(click_at(back_col + 1, back_row));
    assert_eq!(app.active_tab, Tab::Live);
    assert!(!app.can_nav_back());

    // 2. Live -> Rider -> Team -> Rider chain + Right-click & Backspace restoration
    let live_screen2 = render_to_string(&mut app, 132, 46);
    let (rider_col, rider_row) =
        find_text_pos(&live_screen2, "Marc MARQUEZ ↗").expect("rider link");
    assert!(
        app.apply_mouse_event(click_at(rider_col + 1, rider_row))
            .needs_fetch
    );
    assert_eq!(app.active_tab, Tab::Riders);
    assert_eq!(
        app.pending_select,
        Some(PendingSelect::RiderName("Marc MARQUEZ".to_owned()))
    );

    // Populate Riders roster & click Team link inside Riders Details & Visuals
    app.resolved_season_year = Some(SeasonYear::new(2026));
    app.riders = vec![RiderProfile {
        id: None,
        legacy_id: Some(8093),
        full_name: "Marc Marquez".to_owned(),
        number: Some(93),
        country_iso: Some("ES".to_owned()),
        flag_emoji: Some("🇪🇸".to_owned()),
        flag_url: None,
        category_name: Some("MotoGP™".to_owned()),
        team_name: Some("Ducati Lenovo Team".to_owned()),
        constructor_name: Some("Ducati".to_owned()),
        color: None,
        portrait_url: None,
    }];
    app.riders_table.select(Some(0));
    let riders_screen = render_to_string(&mut app, 132, 36);
    assert!(riders_screen.contains("Ducati Lenovo Team ↗"));
    let (team_col, team_row) =
        find_text_pos(&riders_screen, "Ducati Lenovo Team ↗").expect("team link");
    assert!(
        app.apply_mouse_event(click_at(team_col + 1, team_row))
            .needs_fetch
    );
    assert_eq!(app.active_tab, Tab::Teams);
    assert_eq!(
        app.pending_select,
        Some(PendingSelect::TeamName("Ducati Lenovo Team".to_owned()))
    );

    // Populate Teams roster & click Rider link inside Teams Details & Visuals
    app.teams = vec![TeamProfile {
        id: None,
        legacy_id: None,
        name: "Ducati Lenovo Team".to_owned(),
        constructor_name: Some("Ducati".to_owned()),
        team_type: Some("Official".to_owned()),
        color: None,
        rider_names: vec!["Marc Marquez".to_owned(), "Francesco Bagnaia".to_owned()],
        picture_url: None,
    }];
    app.teams_table.select(Some(0));
    let teams_screen = render_to_string(&mut app, 132, 36);
    assert!(teams_screen.contains("Francesco Bagnaia ↗"));
    let (pecco_col, pecco_row) =
        find_text_pos(&teams_screen, "Francesco Bagnaia ↗").expect("team rider link");
    assert!(
        app.apply_mouse_event(click_at(pecco_col + 1, pecco_row))
            .needs_fetch
    );
    assert_eq!(app.active_tab, Tab::Riders);
    assert_eq!(
        app.pending_select,
        Some(PendingSelect::RiderName("Francesco Bagnaia".to_owned()))
    );

    // Unwind full history stack: Right-click -> Teams, Backspace -> Riders, Backspace -> Live
    let _ = app.apply_mouse_event(right_click);
    assert_eq!(app.active_tab, Tab::Teams);
    let _ = app.apply_command(TuiCommand::NavBack);
    assert_eq!(app.active_tab, Tab::Riders);
    let _ = app.apply_command(TuiCommand::NavBack);
    assert_eq!(app.active_tab, Tab::Live);
    assert!(!app.can_nav_back());
}

#[test]
#[allow(clippy::too_many_lines)]
fn renders_clickable_previous_championship_history_for_riders_rookies_and_teams() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    use gpterm_core::ChampionshipHistoryEntry;
    use gpterm_tui::PendingSelect;

    let click_at = |column: u16, row: u16| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    // 1. Rider with multi-year gap (Nicolò Bulega: 2025 MotoGP, 2021 Moto2, 2020 Moto2)
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        show_images: false,
        initial_route: Route::Riders {
            season: Some(SeasonYear::new(2026)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.resolved_season_year = Some(SeasonYear::new(2026));
    app.riders = vec![
        RiderProfile {
            id: None,
            legacy_id: Some(8756),
            full_name: "Nicolò Bulega".to_owned(),
            number: Some(11),
            country_iso: Some("IT".to_owned()),
            flag_emoji: Some("🇮🇹".to_owned()),
            flag_url: None,
            category_name: Some("MotoGP™".to_owned()),
            team_name: Some("Ducati Lenovo Team".to_owned()),
            constructor_name: Some("Ducati".to_owned()),
            color: None,
            portrait_url: None,
        },
        RiderProfile {
            id: None,
            legacy_id: Some(99999),
            full_name: "Brand New Rookie".to_owned(),
            number: Some(99),
            country_iso: Some("FR".to_owned()),
            flag_emoji: Some("🇫🇷".to_owned()),
            flag_url: None,
            category_name: Some("Moto3™".to_owned()),
            team_name: Some("Test Team".to_owned()),
            constructor_name: Some("KTM".to_owned()),
            color: None,
            portrait_url: None,
        },
    ];
    app.riders_table.select(Some(0));
    app.rider_history.insert(
        (8756, 2026),
        vec![
            ChampionshipHistoryEntry {
                season_year: SeasonYear::new(2025),
                category_name: "MotoGP™".to_owned(),
                category_slug: "motogp".to_owned(),
                position: Some(27),
                points: 2.0,
                constructor_name: Some("Ducati".to_owned()),
                starts: Some(2),
                wins: 0,
                matched_name: None,
            },
            ChampionshipHistoryEntry {
                season_year: SeasonYear::new(2021),
                category_name: "Moto2™".to_owned(),
                category_slug: "moto2".to_owned(),
                position: Some(26),
                points: 12.0,
                constructor_name: Some("Kalex".to_owned()),
                starts: Some(16),
                wins: 0,
                matched_name: None,
            },
            ChampionshipHistoryEntry {
                season_year: SeasonYear::new(2020),
                category_name: "Moto2™".to_owned(),
                category_slug: "moto2".to_owned(),
                position: Some(20),
                points: 32.5,
                constructor_name: Some("Kalex".to_owned()),
                starts: Some(15),
                wins: 0,
                matched_name: None,
            },
        ],
    );
    app.rider_history.insert((99999, 2026), Vec::new());

    let bulega_screen = render_to_string(&mut app, 132, 36);
    assert!(bulega_screen.contains("Previous Championships"));
    assert!(bulega_screen.contains("2025 • MotoGP • P27 (2 pts) ↗"));
    assert!(bulega_screen.contains("2021 • Moto2 • P26 (12 pts) ↗"));
    assert!(bulega_screen.contains("2020 • Moto2 • P20 (32.5 pts) ↗"));

    // Click 2021 Moto2 row -> Standings (Riders, 2021, moto2) highlighting Nicolò Bulega
    let (h_col, h_row) =
        find_text_pos(&bulega_screen, "2021 • Moto2 • P26 (12 pts) ↗").expect("rider history link");
    assert!(
        app.apply_mouse_event(click_at(h_col + 2, h_row))
            .needs_fetch
    );
    assert_eq!(app.active_tab, Tab::Standings);
    assert_eq!(app.standings_kind, StandingsKind::Riders);
    assert_eq!(app.selected_season, Some(SeasonYear::new(2021)));
    assert_eq!(app.selected_category, "moto2");
    assert_eq!(
        app.pending_select,
        Some(PendingSelect::StandingName("Nicolò Bulega".to_owned()))
    );

    // Pop back to Riders and verify Rookie empty state renders gracefully
    assert!(app.apply_command(TuiCommand::NavBack));
    assert_eq!(app.active_tab, Tab::Riders);
    app.riders_table.select(Some(1));
    let rookie_screen = render_to_string(&mut app, 132, 36);
    assert!(rookie_screen.contains("Rookie — no previous GP standings"));

    // 2. Teams Previous Championships renders and clicks into Standings -> Teams
    app.active_tab = Tab::Teams;
    app.selected_season = Some(SeasonYear::new(2026));
    app.selected_category = "motogp".to_owned();
    app.teams = vec![TeamProfile {
        id: None,
        legacy_id: None,
        name: "Ducati Lenovo Team".to_owned(),
        constructor_name: Some("Ducati".to_owned()),
        team_type: Some("Official".to_owned()),
        color: None,
        rider_names: vec!["Marc Marquez".to_owned()],
        picture_url: None,
    }];
    app.teams_table.select(Some(0));
    app.team_history.insert(
        ("ducati lenovo team".to_owned(), "motogp".to_owned(), 2026),
        vec![ChampionshipHistoryEntry {
            season_year: SeasonYear::new(2025),
            category_name: "MotoGP™".to_owned(),
            category_slug: "motogp".to_owned(),
            position: Some(1),
            points: 835.0,
            constructor_name: Some("Ducati".to_owned()),
            starts: None,
            wins: 16,
            matched_name: Some("Ducati Lenovo Team".to_owned()),
        }],
    );

    let team_screen = render_to_string(&mut app, 132, 36);
    assert!(team_screen.contains("Previous Championships"));
    assert!(team_screen.contains("2025 • P1 (835 pts) ↗"));
    let (th_col, th_row) =
        find_text_pos(&team_screen, "2025 • P1 (835 pts) ↗").expect("team history link");
    assert!(
        app.apply_mouse_event(click_at(th_col + 2, th_row))
            .needs_fetch
    );
    assert_eq!(app.active_tab, Tab::Standings);
    assert_eq!(app.standings_kind, StandingsKind::Teams);
    assert_eq!(app.selected_season, Some(SeasonYear::new(2025)));
    assert_eq!(
        app.pending_select,
        Some(PendingSelect::StandingName("Ducati Lenovo Team".to_owned()))
    );
}

#[test]
fn hides_category_shortcut_on_single_category_season_and_shows_info_banners() {
    use gpterm_api::CategoryUuid;
    use gpterm_core::domain::Category;

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Standings {
            kind: StandingsKind::Riders,
            season: Some(SeasonYear::new(2027)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.resolved_season_year = Some(SeasonYear::new(2027));
    app.categories = vec![Category {
        id: CategoryUuid::new("cat-mgp"),
        name: "MotoGP™".to_owned(),
        legacy_id: Some(3),
    }];

    // Footer omits `c Cat` when only 1 category exists for 2027
    let screen = render_to_string(&mut app, 132, 32);
    assert!(!screen.contains("c Cat"));

    // Attempting `c` anyway shows a friendly non-error info banner above the footer
    assert!(!app.apply_command(TuiCommand::CycleCategory));
    assert!(
        app.active_info_banner()
            .is_some_and(|m| m.contains("Only one category"))
    );
    let info_screen = render_to_string(&mut app, 132, 32);
    assert!(info_screen.contains("ℹ Only one category"));

    // On Live tab, pressing `[` or `c` shows the locked info banner
    app.active_tab = Tab::Live;
    assert!(!app.apply_command(TuiCommand::PrevSeason));
    assert!(
        app.active_info_banner()
            .is_some_and(|m| m.contains("Live view is locked"))
    );
}

#[test]
fn restricts_detail_link_hitbox_strictly_to_link_text() {
    use crossterm::event::{MouseEvent, MouseEventKind};
    use gpterm_tui::PointerShape;

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.live = Some(sample_live_snapshot());
    app.live_table.select(Some(0));

    let screen = render_to_string(&mut app, 132, 46);
    // Event link in Live Details includes country flag prefix on the same line
    let (link_col, link_row) = find_text_pos(&screen, "VALENCIA TEST ↗").expect("event link");
    let event_row_text = screen
        .lines()
        .nth(usize::from(link_row))
        .expect("event row");
    assert!(event_row_text.contains("🇪🇸") && event_row_text.contains("VALENCIA TEST ↗"));
    let link_w = u16::try_from(ratatui::text::Span::raw("VALENCIA TEST ↗").width()).expect("w");

    // Hovering inside the link text activates Pointer + hovered_nav_target
    let _ = app.apply_mouse_event(MouseEvent {
        kind: MouseEventKind::Moved,
        column: link_col + 2,
        row: link_row,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(app.pointer_shape, PointerShape::Pointer);
    assert!(app.hovered_nav_target().is_some());

    // Hovering empty whitespace to the right on the EXACT same row is NOT clickable
    let _ = app.apply_mouse_event(MouseEvent {
        kind: MouseEventKind::Moved,
        column: link_col + link_w + 3,
        row: link_row,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(app.pointer_shape, PointerShape::Default);
    assert!(app.hovered_nav_target().is_none());
}

#[test]
fn orders_live_details_weather_rider_separator_next_event_and_deduplicates_wide_banner() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.now_override = Some(
        Utc.with_ymd_and_hms(2026, 12, 1, 10, 0, 0)
            .single()
            .expect("fixed utc"),
    );
    app.live = Some(sample_live_snapshot());
    app.live_table.select(Some(0));

    // Wide terminal (Details & Visuals visible):
    // 1. Centered circuit title sits directly below the circuit map and 1 row above the legend
    // 2. Track Weather -> Rider -> horizontal separator -> Next Session at bottom
    // 3. Top banner omits countdown/date to avoid duplicating Details & Visuals
    let wide = render_to_string(&mut app, 132, 46);
    let (_, legend_row) = find_text_pos(&wide, "FL/I1-I3").expect("legend");
    // Centered circuit caption sits directly on the row immediately above the legend
    // (after at least 3 rows of circuit image/Braille area starting at row 4).
    assert!(legend_row >= 8);
    let caption_line = wide
        .lines()
        .nth(usize::from(legend_row - 1))
        .expect("circuit caption row above legend");
    let caption_right: String = caption_line.chars().skip(88).collect();
    assert!(caption_right.contains("Circuit Ricardo Tormo"));
    let (_, weather_row) = find_text_pos(&wide, "Track Weather").expect("weather");
    let (_, rider_row) = find_text_pos(&wide, "Marc MARQUEZ ↗").expect("rider");
    let sep_row = wide
        .lines()
        .enumerate()
        .skip(usize::from(rider_row) + 1)
        .find_map(|(r, line)| {
            let right_slice = line.chars().skip(88).collect::<String>();
            right_slice
                .contains("────────")
                .then(|| u16::try_from(r).ok())?
        })
        .expect("details horizontal separator below rider");
    let next_row = wide
        .lines()
        .enumerate()
        .skip(usize::from(sep_row) + 1)
        .find_map(|(r, line)| {
            let right_slice = line.chars().skip(88).collect::<String>();
            right_slice
                .contains("Next")
                .then(|| u16::try_from(r).ok())?
        })
        .expect("next section in details below separator");
    assert!(legend_row < weather_row);
    assert!(weather_row < rider_row);
    assert!(rider_row < sep_row);
    assert!(sep_row < next_row);

    // Top banner row (row 5) has Next Session without the countdown (`1d 04h`)
    let banner_next_line = wide.lines().nth(5).expect("banner next row");
    assert!(banner_next_line.contains("Next Session"));
    assert!(!banner_next_line.contains("1d 04h"));

    // Narrow terminal (< 110 cols, no Details & Visuals): top banner keeps countdown
    let narrow = render_to_string(&mut app, 100, 32);
    let narrow_banner_next = narrow.lines().nth(5).expect("narrow banner next row");
    assert!(narrow_banner_next.contains("1d 04h"));
}

#[test]
fn zoom_skips_background_image_reencode_and_fits_small_photos_natively() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Riders {
            season: Some(SeasonYear::new(2026)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.use_braille_circuits = false;
    let photo_url = "https://resources.motogp.com/rider-small.png".to_owned();
    app.riders = vec![RiderProfile {
        id: Some(gpterm_api::RiderUuid::new("rider-93")),
        legacy_id: Some(1917),
        full_name: "Marc MARQUEZ".to_owned(),
        number: Some(93),
        country_iso: Some("ES".to_owned()),
        flag_emoji: Some("🇪🇸".to_owned()),
        flag_url: None,
        category_name: Some("MotoGP".to_owned()),
        team_name: Some("Ducati Lenovo Team".to_owned()),
        constructor_name: Some("Ducati".to_owned()),
        color: OfficialColorPair::from_api_hex(Some("#cc0000"), Some("#ffffff")),
        portrait_url: Some(photo_url.clone()),
    }];
    app.riders_table.select(Some(0));

    // Create a small 80x80 portrait (10x5 cells at default 8x16 font size) in a StatefulProtocol.
    let small_img = DynamicImage::ImageRgb8(RgbImage::from_pixel(80, 80, Rgb([200, 40, 40])));
    let picker = ratatui_image::picker::Picker::halfblocks();
    app.images
        .insert(photo_url.clone(), picker.new_resize_protocol(small_img));
    app.show_circuit_zoom = true;

    // First zoomed frame encodes once for the fullscreen popup (skipping the occluded side panel).
    let zoomed = render_to_string(&mut app, 140, 46);
    assert!(zoomed.contains("Marc MARQUEZ"));
    let proto = app.images.get_mut(&photo_url).expect("photo protocol");
    assert!(
        proto.last_encoding_result().is_some(),
        "first zoomed frame should encode the zoomed photo once"
    );

    // Second zoomed frame at the same viewport must NOT re-encode (if the occluded background
    // side panel had rendered the same protocol, it would have mutated last_encoding_area and
    // forced a re-encode on every frame).
    let _ = render_to_string(&mut app, 140, 46);
    let proto = app.images.get_mut(&photo_url).expect("photo protocol");
    assert!(
        proto.last_encoding_result().is_none(),
        "subsequent zoomed frame must reuse cached encoding without background double-encode"
    );
}

#[test]
fn renders_enriched_live_session_and_rider_telemetry_in_en_and_fr() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    let mut snap = sample_live_snapshot();
    snap.total_laps = Some(25);
    app.live = Some(snap);
    // Select P2 rider (Fabio QUARTARARO) who has bike, best_lap_num/laps, leader+prev gaps, and Pit.
    app.live_table.select(Some(1));

    let en = render_to_string(&mut app, 136, 48);
    assert!(en.contains("Session: Session 2 • 13:20 - 01/12/2026"));
    assert!(en.contains("Distance: 25 laps"));
    assert!(en.contains("Bike: Honda"));
    assert!(en.contains("Best: 1'29.310 (Lap 15/19)"));
    assert!(en.contains("Last: 1'29.800"));
    assert!(en.contains("Gap: +0.208 leader • +0.077 prev"));
    assert!(en.contains("Track: In Pit (Box)"));

    // Select P1 leader (Marc MARQUEZ): On Track, no redundant +0.000 Gap line.
    app.live_table.select(Some(0));
    let en_leader = render_to_string(&mut app, 136, 48);
    assert!(en_leader.contains("Bike: Ducati"));
    assert!(en_leader.contains("Best: 1'29.102 (Lap 18/24)"));
    assert!(en_leader.contains("Track: On Track"));
    assert!(!en_leader.contains("Gap:"));

    // Switch to French locale and verify full i18n coverage.
    app.locale = Locale::Fr;
    app.live_table.select(Some(1));
    let fr = render_to_string(&mut app, 136, 48);
    assert!(fr.contains("Séance: Session 2 • 13:20 - 01/12/2026"));
    assert!(fr.contains("Distance: 25 tours"));
    assert!(fr.contains("Moto: Honda"));
    assert!(fr.contains("Meilleur: 1'29.310 (Tour 15/19)"));
    assert!(fr.contains("Dernier: 1'29.800"));
    assert!(fr.contains("Écart: +0.208 leader • +0.077 préc."));
    assert!(fr.contains("Piste: Aux stands"));
}

#[test]
fn toggles_live_footer_between_auto_and_red_manual_indicator() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.theme = TuiTheme::new(ColorMode::TrueColor);
    app.live = Some(sample_live_snapshot());

    assert!(app.auto_refresh);
    assert!(contextual_footer_bar(&app).contains("Space Auto"));
    let auto_screen = render_to_string(&mut app, 128, 30);
    assert!(auto_screen.contains("Space Auto"));
    assert!(!auto_screen.contains("Space Manual"));

    // Toggle to Manual mode -> label switches to Space Manual in MotoGP red + bold
    assert!(!app.apply_command(TuiCommand::ToggleAutoRefresh));
    assert!(!app.auto_refresh);
    assert!(contextual_footer_bar(&app).contains("Space Manual"));

    let backend = TestBackend::new(128, 30);
    let Ok(mut terminal) = Terminal::new(backend);
    let _ = terminal.draw(|frame| render(frame, &mut app));
    let buf = terminal.backend().buffer();
    let (manual_x, manual_y) = (0..buf.area.height)
        .find_map(|y| {
            let row: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            row.find("Space Manual").map(|byte_idx| {
                let x = u16::try_from(row[..byte_idx].chars().count()).expect("x fits u16");
                (x, y)
            })
        })
        .expect("Space Manual present in footer");
    let cell = &buf[(manual_x, manual_y)];
    assert_eq!(cell.fg, Color::Rgb(225, 6, 0));
    assert!(cell.modifier.contains(Modifier::BOLD));

    // Verify French localization switches cleanly to `Espace Manuel`
    app.locale = Locale::Fr;
    assert!(contextual_footer_bar(&app).contains("Espace Manuel"));
    let fr_screen = render_to_string(&mut app, 128, 30);
    assert!(fr_screen.contains("Espace Manuel"));
}

#[test]
fn live_polling_stays_active_across_red_flag_interrupted_and_delayed_until_finished() {
    use chrono::{TimeZone, Utc};
    use gpterm_core::LiveSessionState;

    let now = Utc
        .with_ymd_and_hms(2027, 3, 2, 8, 15, 0)
        .single()
        .expect("utc");
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.now_override = Some(now);

    let mut snap = sample_live_snapshot();
    // Next scheduled session is 3 hours later (outside live wake-up window)
    snap.active_schedule_slot = None;
    snap.next_up = Some(UpcomingSchedule {
        is_next_event: false,
        event_name: "PT Grand Prix of Thailand".to_owned(),
        event_short_name: Some("THA".to_owned()),
        country_iso: Some("TH".to_owned()),
        flag_emoji: Some("🇹🇭".to_owned()),
        circuit_name: Some("Chang".to_owned()),
        event_categories: vec![],
        category_name: Some("MotoGP".to_owned()),
        session_label: Some("RAC".to_owned()),
        start_iso: Some("2027-03-02T11:15:00+00:00".to_owned()),
        end_iso: Some("2027-03-02T12:00:00+00:00".to_owned()),
    });

    // 1. LIVE ("S") -> active polling
    snap.is_live = true;
    snap.status_code = Some("S".to_owned());
    app.live = Some(snap.clone());
    assert_eq!(
        app.live.as_ref().expect("live").session_state(),
        LiveSessionState::Live
    );
    assert!(app.is_live_polling_active());

    // 2. LIVE -> RED FLAG / INTERRUPTED / DELAYED: upstream `is_session_live()` is false, MUST keep polling!
    for (code, expected_state, expected_badge) in [
        ("R", LiveSessionState::RedFlag, "RED FLAG"),
        ("I", LiveSessionState::Interrupted, "INTERRUPTED"),
        ("D", LiveSessionState::Delayed, "DELAYED"),
    ] {
        let mut s = snap.clone();
        s.is_live = false;
        s.status_code = Some(code.to_owned());
        assert_eq!(s.session_state(), expected_state);
        app.live = Some(s);
        assert!(
            app.is_live_polling_active(),
            "polling must remain active during {expected_state:?}"
        );
        let screen = render_to_string(&mut app, 128, 36);
        assert!(screen.contains(expected_badge));
        assert!(screen.contains("[Auto: 3s]"));
        assert!(!screen.contains("Standby"));
    }

    // 3. Lowercase "s" must also be recognized by DTO helper
    let lowercase_head = gpterm_api::models::live_timing::LiveTimingHeadDto {
        session_status_id: Some("s".to_owned()),
        ..gpterm_api::models::live_timing::LiveTimingHeadDto::default()
    };
    assert!(lowercase_head.is_session_live());

    // 4. Transition to FINISHED ("F") -> drops cleanly to Standby
    let mut finished = snap;
    finished.is_live = false;
    finished.status_code = Some("F".to_owned());
    app.live = Some(finished);
    assert_eq!(
        app.live.as_ref().expect("live").session_state(),
        LiveSessionState::Finished
    );
    assert!(!app.is_live_polling_active());
}

#[test]
fn tab_switch_clears_abandoned_pending_select_and_refresh_sets_one_shot_force_flag() {
    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    app.live = Some(sample_live_snapshot());

    // 1. User clicks Rider cross-link -> sets PendingSelect::RiderName("Marc MARQUEZ")
    assert!(app.navigate_to(gpterm_tui::NavTarget::Rider {
        name: "Marc MARQUEZ".to_owned(),
        season: Some(SeasonYear::new(2026)),
        category: Some("motogp".to_owned()),
    }));
    assert!(app.pending_select.is_some());

    // 2. Before Riders fetch completes, user switches to Standings tab -> abandoned pending_select MUST be cleared
    assert!(app.apply_command(TuiCommand::SelectTab(Tab::Standings)));
    assert_eq!(
        app.pending_select, None,
        "switching tabs must clear abandoned pending_select from prior cross-link"
    );

    // 3. Pressing `r` sets one-shot force-refresh flag
    assert!(app.apply_command(TuiCommand::Refresh));
    assert!(app.take_force_refresh());
    assert!(!app.take_force_refresh());
}

#[test]
fn stepping_from_moto2_2026_to_single_category_2027_does_not_trap_category_selection() {
    use gpterm_api::{CategoryUuid, SeasonUuid};
    use gpterm_core::domain::Category;

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Standings {
            kind: StandingsKind::Riders,
            season: Some(SeasonYear::new(2026)),
            category: Some("Moto2™".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.seasons = vec![
        Season {
            id: SeasonUuid::new("s-2027"),
            year: SeasonYear::new(2027),
            is_current: true,
        },
        Season {
            id: SeasonUuid::new("s-2026"),
            year: SeasonYear::new(2026),
            is_current: false,
        },
    ];

    // Step from 2026 (Moto2) to 2027 (only MotoGP exists)
    assert!(app.apply_command(TuiCommand::NextSeason));
    assert_eq!(app.selected_season, Some(SeasonYear::new(2027)));

    // Simulate 2027 categories arriving with only MotoGP™
    app.categories = vec![Category {
        id: CategoryUuid::new("cat-mgp"),
        name: "MotoGP™".to_owned(),
        legacy_id: Some(3),
    }];

    // 1. Automatic category reconciliation recovers onto MotoGP™ immediately
    assert!(app.reconcile_selected_category());
    assert_eq!(app.selected_category, "MotoGP™");
    assert!(!app.reconcile_selected_category());

    // 2. Manual `c` cycling also recovers if category ever drifted onto an unavailable class
    app.selected_category = "Moto2™".to_owned();
    assert!(app.apply_command(TuiCommand::CycleCategory));
    assert_eq!(app.selected_category, "MotoGP™");
}

#[test]
fn in_memory_image_cache_enforces_upper_bound_and_caches_braille_frames() {
    use gpterm_tui::MAX_RAM_IMAGES;
    use image::{DynamicImage, Rgb, RgbImage};

    // 1. Braille mode: stores ONLY raw_images, strictly bounded <= MAX_RAM_IMAGES (24)
    let mut braille_app = TuiApp::new(TuiOptions::default());
    braille_app.use_braille_circuits = true;
    let picker = ratatui_image::picker::Picker::halfblocks();

    for idx in 0..60_usize {
        let url = format!("https://photos.motogp.com/asset-{idx}.png");
        let img = DynamicImage::ImageRgb8(RgbImage::from_pixel(64, 64, Rgb([200, 10, 10])));
        braille_app.cache_decoded_image(url, img, Some(&picker));
    }
    assert!(
        braille_app.raw_images.len() <= MAX_RAM_IMAGES,
        "raw_images grew unbounded: {}",
        braille_app.raw_images.len()
    );
    assert!(
        braille_app.images.is_empty(),
        "Braille mode must not retain duplicate protocol images"
    );
    assert!(braille_app.has_cached_image("https://photos.motogp.com/asset-59.png"));
    assert!(!braille_app.has_cached_image("https://photos.motogp.com/asset-0.png"));

    // Verify Braille frame rendering populates the memoized Braille cache
    let mut live = sample_live_snapshot();
    live.circuit_asset_url = Some("https://photos.motogp.com/asset-59.png".to_owned());
    braille_app.live = Some(live);
    let _ = render_to_string(&mut braille_app, 140, 40);
    assert_eq!(braille_app.braille_cache_len(), 1);
    let _ = render_to_string(&mut braille_app, 140, 40);
    assert_eq!(braille_app.braille_cache_len(), 1);

    // 2. Native HD mode: stores ONLY protocol images, strictly bounded <= MAX_RAM_IMAGES
    let mut hd_app = TuiApp::new(TuiOptions::default());
    hd_app.use_braille_circuits = false;
    for idx in 0..60_usize {
        let url = format!("https://photos.motogp.com/hd-{idx}.png");
        let img = DynamicImage::ImageRgb8(RgbImage::from_pixel(32, 32, Rgb([20, 40, 200])));
        hd_app.cache_decoded_image(url, img, Some(&picker));
    }
    assert!(hd_app.images.len() <= MAX_RAM_IMAGES);
    assert!(
        hd_app.raw_images.is_empty(),
        "native HD mode must not duplicate uncompressed raw_images"
    );
    assert!(hd_app.has_cached_image("https://photos.motogp.com/hd-59.png"));
    assert!(!hd_app.has_cached_image("https://photos.motogp.com/hd-0.png"));
}

#[test]
fn flag_safe_backend_draw_scales_linearly_on_large_frame_and_preserves_flag_wipe() {
    use std::io;
    use std::sync::{Arc, Mutex};

    use gpterm_tui::FlagSafeBackend;
    use ratatui::layout::Size;
    use ratatui::text::Line;
    use ratatui::widgets::Paragraph;

    #[derive(Clone, Default)]
    struct SharedBuf(Arc<Mutex<Vec<u8>>>);
    impl io::Write for SharedBuf {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("buf lock").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let sink = SharedBuf::default();
    let backend = FlagSafeBackend::with_fixed_size(sink.clone(), Size::new(180, 50));
    let mut terminal = Terminal::new(backend).expect("flag-safe terminal");

    // Frame 1: seed a large 180x50 screen with flag emojis on several rows
    terminal
        .draw(|frame| {
            let area = frame.area();
            let lines: Vec<Line<'_>> = (0..area.height)
                .map(|y| {
                    if y % 5 == 0 {
                        Line::from(format!("🇪🇸 Row {y:02} {}", "x".repeat(160)))
                    } else {
                        Line::from(format!("   Row {y:02} {}", "y".repeat(160)))
                    }
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), area);
        })
        .expect("frame 1");

    // Frame 2: full screen redraw shifting flags to different rows — must stay linear O(N)
    sink.0.lock().expect("clear buf").clear();
    let started = std::time::Instant::now();
    terminal
        .draw(|frame| {
            let area = frame.area();
            let lines: Vec<Line<'_>> = (0..area.height)
                .map(|y| {
                    if y % 5 == 1 {
                        Line::from(format!("🇫🇷 Shifted {y:02} {}", "z".repeat(155)))
                    } else {
                        Line::from(format!("   Clean   {y:02} {}", "w".repeat(155)))
                    }
                })
                .collect();
            frame.render_widget(Paragraph::new(lines), area);
        })
        .expect("frame 2");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "FlagSafeBackend::draw took too long: {:?}",
        started.elapsed()
    );
    let frame2 = String::from_utf8(sink.0.lock().expect("read buf").clone()).expect("utf8");
    assert!(
        frame2.contains("\x1b[2K"),
        "dirty flag rows must still receive surgical line wipes"
    );
    assert!(
        !frame2.contains("\x1b[2J"),
        "incremental flag wipes must not emit full-screen clears"
    );
}

#[test]
fn live_view_cross_links_use_event_short_name_and_live_season() {
    use gpterm_tui::NavTarget;

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Dashboard,
        ..TuiOptions::default()
    });
    // Simulate previously browsing 2025 before returning to 2027 Live
    app.selected_season = Some(SeasonYear::new(2025));
    app.live = Some(sample_live_snapshot());

    let _ = render_to_string(&mut app, 140, 42);

    let targets: Vec<NavTarget> = (0..16)
        .filter_map(|i| app.hit_map.nav_target(i).cloned())
        .collect();

    let event_link = targets.iter().find_map(|target| {
        if let NavTarget::CalendarEvent {
            event_query,
            season,
            ..
        } = target
        {
            Some((event_query.clone(), *season))
        } else {
            None
        }
    });
    assert_eq!(
        event_link,
        Some(("VC1".to_owned(), Some(SeasonYear::new(2027)))),
        "Live event link must pass event_short_name ('VC1') and live season (2027)"
    );

    let rider_season = targets.iter().find_map(|target| {
        if let NavTarget::Rider { season, .. } = target {
            Some(*season)
        } else {
            None
        }
    });
    assert_eq!(rider_season, Some(Some(SeasonYear::new(2027))));

    let team_season = targets.iter().find_map(|target| {
        if let NavTarget::Team { season, .. } = target {
            Some(*season)
        } else {
            None
        }
    });
    assert_eq!(team_season, Some(Some(SeasonYear::new(2027))));
}

#[test]
fn open_file_in_system_viewer_errors_cleanly_on_missing_path() {
    let missing = std::env::temp_dir().join("gpterm_nonexistent_visual_asset_v010.png");
    let err = gpterm_tui::open_file_in_system_viewer(&missing)
        .expect_err("missing file must return ExternalViewer error");
    assert!(err.to_string().contains("not found"));
}

#[test]
fn restore_terminal_best_effort_is_idempotent_when_inactive() {
    gpterm_tui::terminal::restore_terminal_best_effort();
    gpterm_tui::terminal::restore_terminal_best_effort();
}

#[test]
fn zoom_popup_clears_background_hit_zones_and_closes_only_on_outside_or_right_click() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let mouse = |kind: MouseEventKind, column: u16, row: u16| MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };

    let mut app = TuiApp::new(TuiOptions {
        locale: Locale::En,
        initial_route: Route::Riders {
            season: Some(SeasonYear::new(2026)),
            category: Some("motogp".to_owned()),
        },
        ..TuiOptions::default()
    });
    app.riders = vec![RiderProfile {
        id: Some(gpterm_api::RiderUuid::new("r-46")),
        legacy_id: Some(46),
        full_name: "Valentino ROSSI".to_owned(),
        number: Some(46),
        country_iso: Some("IT".to_owned()),
        flag_emoji: Some("🇮🇹".to_owned()),
        flag_url: None,
        category_name: Some("MotoGP".to_owned()),
        team_name: Some("Movistar Yamaha MotoGP".to_owned()),
        constructor_name: Some("Yamaha".to_owned()),
        color: OfficialColorPair::from_api_hex(Some("#0022aa"), Some("#ffffff")),
        portrait_url: Some("https://resources.motogp.com/rossi.png".to_owned()),
    }];
    app.riders_table.select(Some(0));

    // Render normal view -> locate `(z) Zoom` and `(o) Open HD` on the right-hand side panel.
    let screen = render_to_string(&mut app, 132, 36);
    let (z_col, z_row) = find_text_pos(&screen, "(z) Zoom").expect("(z) Zoom button");
    let (o_col, o_row) = find_text_pos(&screen, "(o) Open HD").expect("(o) Open HD button");

    // Clicking `(z) Zoom` opens the fullscreen popup.
    let open_zoom =
        app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), z_col, z_row));
    assert!(!open_zoom.needs_fetch);
    assert!(app.show_circuit_zoom);

    // Render with zoom popup open -> background `(z)` and `(o)` hitboxes MUST be cleared.
    let _ = render_to_string(&mut app, 132, 36);
    let inside_o =
        app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), o_col, o_row));
    assert!(
        !inside_o.open_external,
        "clicking inside zoom popup over old background `(o)` coordinates must not trigger external open"
    );
    assert!(
        app.show_circuit_zoom,
        "clicking inside zoom popup over old background coordinates must keep popup open"
    );

    // Clicking outside the centered 96%x94% popup (corner 0, 0) closes it cleanly.
    let _ = app.apply_mouse_event(mouse(MouseEventKind::Down(MouseButton::Left), 0, 0));
    assert!(!app.show_circuit_zoom);
}
