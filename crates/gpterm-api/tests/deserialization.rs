//! Unit tests verifying defensive JSON deserialization against real captured MotoGP API fixtures,
//! historical/2023–2026/2027+ weekend formats, and degraded/partial payloads.

use gpterm_api::SessionKind;
use gpterm_api::models::broadcast::{BroadcastEventDto, BroadcastRiderDto, BroadcastTeamDto};
use gpterm_api::models::live_timing::LiveTimingFeedDto;
use gpterm_api::models::results::{
    BmwAwardResponseDto, GridPositionDto, ResultsCategoryDto, ResultsEventDto, ResultsSessionDto,
    SeasonDto, SessionClassificationResponseDto, StandingsResponseDto,
};

#[test]
fn deserializes_real_results_seasons_and_categories() {
    let seasons: Vec<SeasonDto> =
        serde_json::from_str(include_str!("fixtures/results_seasons.json"))
            .expect("valid seasons fixture");
    assert!(!seasons.is_empty());
    assert!(seasons.iter().any(|s| s.year.value() == 2027 && s.current));
    assert!(seasons.iter().any(|s| s.year.value() == 2025));
    assert!(seasons.iter().any(|s| s.year.value() == 2022));

    let categories: Vec<ResultsCategoryDto> =
        serde_json::from_str(include_str!("fixtures/results_categories_2025.json"))
            .expect("valid categories fixture");
    assert_eq!(categories.len(), 4);
    assert!(categories.iter().any(|c| c.legacy_id == Some(3)));
}

#[test]
fn deserializes_real_events_and_multi_era_sessions() {
    let events: Vec<ResultsEventDto> =
        serde_json::from_str(include_str!("fixtures/results_events_2025.json"))
            .expect("valid events fixture");
    assert_eq!(events.len(), 4);
    assert!(events.iter().any(|e| !e.test && e.toad_api_uuid.is_some()));
    assert!(events.iter().any(|e| e.test));

    // Sprint Era v1 (2025): FP1, PR, FP2, Q1, Q2, SPR, WUP, RAC
    let sessions_2025: Vec<ResultsSessionDto> =
        serde_json::from_str(include_str!("fixtures/results_sessions_2025_tha.json"))
            .expect("valid 2025 sessions fixture");
    let labels_2025: Vec<String> = sessions_2025
        .iter()
        .map(ResultsSessionDto::short_label)
        .collect();
    assert_eq!(
        labels_2025,
        vec!["FP1", "PR", "FP2", "Q1", "Q2", "SPR", "WUP", "RAC"]
    );
    assert_eq!(sessions_2025[1].kind(), SessionKind::Practice);
    assert_eq!(sessions_2025[5].kind(), SessionKind::Sprint);

    // Historical pre-2023 (2022): FP1..FP4, Q1, Q2, WUP, RAC (no Sprint)
    let sessions_2022: Vec<ResultsSessionDto> =
        serde_json::from_str(include_str!("fixtures/results_sessions_2022_hist.json"))
            .expect("valid 2022 historical sessions fixture");
    assert!(
        !sessions_2022
            .iter()
            .any(|s| s.kind() == SessionKind::Sprint)
    );
    assert!(sessions_2022.iter().any(|s| s.short_label() == "FP4"));

    // Sprint Era v2 (2027+): FP1, FP2, Sprint Qualifying (SQ), FP3, Q1, Q2, SPR, Sighting Laps (SL), RAC, no WUP + future unknown code
    let sessions_2027: Vec<ResultsSessionDto> = serde_json::from_str(include_str!(
        "fixtures/results_sessions_2027_synthetic.json"
    ))
    .expect("valid 2027 synthetic sessions fixture");
    assert!(
        sessions_2027
            .iter()
            .any(|s| s.kind() == SessionKind::SprintQualifying)
    );
    assert!(
        sessions_2027
            .iter()
            .any(|s| s.kind() == SessionKind::SightingLap)
    );
    assert!(
        !sessions_2027
            .iter()
            .any(|s| s.kind() == SessionKind::WarmUp)
    );
    assert!(
        sessions_2027
            .iter()
            .any(|s| s.kind() == SessionKind::Other("SUPERPOLE".to_owned()))
    );
}

#[test]
fn deserializes_race_and_qualifying_classifications_grid_and_standings() {
    let race: SessionClassificationResponseDto = serde_json::from_str(include_str!(
        "fixtures/results_classification_race_2025.json"
    ))
    .expect("valid race classification fixture");
    assert_eq!(race.classification.len(), 5);
    assert_eq!(race.classification[0].position, Some(1));
    assert_eq!(race.classification[0].points, Some(25.0));
    assert!(race.classification[0].time.is_some());
    assert!(!race.records.is_empty());

    let q2: SessionClassificationResponseDto =
        serde_json::from_str(include_str!("fixtures/results_classification_q2_2025.json"))
            .expect("valid Q2 classification fixture");
    assert_eq!(q2.classification.len(), 3);
    assert!(q2.classification[0].best_lap.is_some());
    assert!(q2.classification[0].top_speed.is_some());
    assert!(q2.classification[0].points.is_none());

    let grid: Vec<GridPositionDto> =
        serde_json::from_str(include_str!("fixtures/results_event_grid_2025.json"))
            .expect("valid event grid fixture");
    assert_eq!(grid.len(), 4);
    assert_eq!(grid[0].qualifying_position, Some(1));

    let standings: StandingsResponseDto =
        serde_json::from_str(include_str!("fixtures/results_standings_riders_2025.json"))
            .expect("valid rider standings fixture");
    assert_eq!(standings.classification.len(), 4);
    assert_eq!(standings.classification[0].position, Some(1));
    assert!(standings.xml_file.is_some());

    let bmw: BmwAwardResponseDto = serde_json::from_str(include_str!(
        "fixtures/results_standings_bmwaward_2025.json"
    ))
    .expect("valid BMW M Award fixture");
    assert_eq!(bmw.classification.len(), 4);
    assert_eq!(bmw.classification[0].points, Some(351.0));
    assert!(
        bmw.file
            .as_deref()
            .unwrap_or_default()
            .contains("BMW_Award.pdf")
    );
}

#[test]
fn deserializes_live_timing_feed_and_normalizes_official_colors() {
    let feed: LiveTimingFeedDto =
        serde_json::from_str(include_str!("fixtures/live_timing_lite_2027_test.json"))
            .expect("valid live timing fixture");
    assert_eq!(feed.head.category.as_deref(), Some("MotoGP"));
    assert_eq!(feed.head.session_kind(), SessionKind::FreePractice);
    assert!(!feed.head.is_session_live());

    let ordered = feed.ordered_riders();
    assert_eq!(ordered.len(), 5);
    assert_eq!(ordered[0].order, Some(1));
    assert_eq!(ordered[0].pos, Some(1));
    // Live Timing emits pos: -1 for unclassified (NC) riders; deserializes safely to None
    assert_eq!(ordered[4].order, Some(23));
    assert_eq!(ordered[4].pos, None);
    assert_eq!(ordered[4].status_name.as_deref(), Some("NC"));
    // Live Timing omits leading '#', normalized_color_hex restores it
    assert_eq!(
        ordered[0].normalized_color_hex().as_deref(),
        Some("#e50000")
    );
    assert_eq!(
        ordered[0].normalized_text_color_hex().as_deref(),
        Some("#ffffff")
    );

    let event = feed.event.as_ref().expect("embedded event block");
    assert_eq!(event.season, Some(2027));
    assert!(
        event
            .assets
            .iter()
            .any(|a| a.kind.as_deref() == Some("FLAG"))
    );
    assert!(
        event
            .circuit
            .as_ref()
            .and_then(|c| c.asset.as_deref())
            .is_some()
    );
}

#[test]
fn deserializes_broadcast_events_riders_and_teams_including_pulselive_quirks() {
    let events: Vec<BroadcastEventDto> =
        serde_json::from_str(include_str!("fixtures/broadcast_events_2025.json"))
            .expect("valid broadcast events fixture");
    assert_eq!(events.len(), 2);
    // Verify upstream "lenght" typo deserializes cleanly into `length`
    let first_track = &events[0].circuit.as_ref().expect("circuit").tracks[0];
    assert_eq!(first_track.length.as_deref(), Some("4657"));
    assert_eq!(
        first_track.length_units.as_ref().and_then(|u| u.meters),
        Some(4657.0)
    );

    let detail: BroadcastEventDto =
        serde_json::from_str(include_str!("fixtures/broadcast_event_detail_2025.json"))
            .expect("valid broadcast event detail fixture");
    assert_eq!(detail.broadcasts.len(), 5);
    assert!(detail.schedule.is_some());
    assert!(
        detail
            .assets
            .iter()
            .any(|a| a.kind.as_deref() == Some("FLAG"))
    );

    let riders: Vec<BroadcastRiderDto> =
        serde_json::from_str(include_str!("fixtures/broadcast_riders_2025.json"))
            .expect("valid broadcast riders fixture");
    assert_eq!(riders.len(), 3);
    assert!(
        riders[0]
            .country
            .as_ref()
            .and_then(|c| c.flag.as_deref())
            .is_some()
    );

    let rider_detail: BroadcastRiderDto =
        serde_json::from_str(include_str!("fixtures/broadcast_rider_detail.json"))
            .expect("valid broadcast rider detail fixture");
    assert_eq!(rider_detail.career.len(), 3);
    assert_eq!(
        rider_detail.career[0]
            .team
            .as_ref()
            .and_then(|t| t.color.as_deref()),
        Some("#ad0000")
    );

    let teams: Vec<BroadcastTeamDto> =
        serde_json::from_str(include_str!("fixtures/broadcast_teams_motogp_2025.json"))
            .expect("valid broadcast teams fixture");
    assert_eq!(teams.len(), 3);
    assert!(
        teams[0]
            .color
            .as_deref()
            .unwrap_or_default()
            .starts_with('#')
    );

    let stats: Vec<gpterm_api::models::broadcast::RiderSeasonStatDto> = serde_json::from_str(
        include_str!("fixtures/broadcast_rider_statistics_bulega.json"),
    )
    .expect("valid rider statistics fixture");
    assert_eq!(stats.len(), 5);
    assert_eq!(stats[0].season, Some(2026));
    assert_eq!(stats[0].starts, 0);
    assert_eq!(stats[0].position, None);
    assert_eq!(stats[1].season, Some(2025));
    assert_eq!(stats[1].position, Some(27));
    assert_eq!(stats[2].season, Some(2021));
    assert_eq!(stats[2].category.as_deref(), Some("Moto2™"));
    assert_eq!(stats[2].points, Some(12.5));
}

#[test]
fn handles_degraded_and_minimal_payloads_defensively() {
    let empty_live: LiveTimingFeedDto =
        serde_json::from_str("{}").expect("empty live timing object should deserialize");
    assert!(empty_live.ordered_riders().is_empty());

    let partial_cls: SessionClassificationResponseDto =
        serde_json::from_str(r#"{"classification":[{"position":null,"rider":{}}]}"#)
            .expect("partial classification should deserialize");
    assert_eq!(partial_cls.classification.len(), 1);
    assert!(partial_cls.classification[0].position.is_none());

    // Official test sessions (e.g., 2027 VC1) emit `session_files` entries as bare URL strings instead of objects
    let test_session: ResultsSessionDto = serde_json::from_str(
        r#"{
            "id": "vc1-fp1",
            "type": "FP",
            "number": 1,
            "session_files": {
                "classification": "https://resources.motogp.com/files/results/2027/VC1/MotoGP/FP1/Classification.pdf",
                "analysis": {"url": "https://resources.motogp.com/files/results/2027/VC1/MotoGP/FP1/Analysis.pdf", "menu_position": 2},
                "empty": null
            }
        }"#,
    )
    .expect("test session with string session_files should deserialize");
    assert_eq!(
        test_session.session_files["classification"].non_empty_url(),
        Some("https://resources.motogp.com/files/results/2027/VC1/MotoGP/FP1/Classification.pdf")
    );
    assert_eq!(
        test_session.session_files["analysis"].menu_position,
        Some(2)
    );
    assert!(
        test_session.session_files["empty"]
            .non_empty_url()
            .is_none()
    );

    // Official test session classification emits `fastest_lap` instead of `best_lap.time`
    let test_cls: SessionClassificationResponseDto = serde_json::from_str(
        r#"{
            "classification": [
                {"position": 1, "rider": {"full_name": "Fermin Aldeguer"}, "fastest_lap": "01:29.834", "total_laps": 28},
                {"position": null, "rider": {"full_name": "Pol Espargaro"}, "fastest_lap": "", "total_laps": null}
            ]
        }"#,
    )
    .expect("test classification with fastest_lap should deserialize");
    assert_eq!(test_cls.classification[0].primary_time(), Some("01:29.834"));
    assert_eq!(test_cls.classification[1].primary_time(), None);
}

#[test]
fn deserializes_v2_world_standings_riders_constructors_and_teams() {
    use gpterm_api::models::results::WorldStandingsResponseDto;

    let riders: WorldStandingsResponseDto = serde_json::from_str(include_str!(
        "fixtures/results_v2_world_standings_riders_2026.json"
    ))
    .expect("valid v2 riders fixture");
    assert_eq!(riders.official, Some(true));
    assert!(
        riders
            .files
            .as_ref()
            .and_then(|f| f.pdf.as_deref())
            .is_some()
    );
    assert_eq!(riders.classification.rider.len(), 6);
    assert_eq!(
        riders.classification.rider[0].rider.full_name.as_deref(),
        Some("Marc Marquez")
    );
    assert_eq!(
        riders.classification.rider[0].team_name.as_deref(),
        Some("Ducati Lenovo Team")
    );
    assert_eq!(riders.classification.rider[0].points, Some(459.0));

    let ctors: WorldStandingsResponseDto = serde_json::from_str(include_str!(
        "fixtures/results_v2_world_standings_constructors_2026.json"
    ))
    .expect("valid v2 constructors fixture");
    assert_eq!(ctors.classification.constructor.len(), 5);
    assert_eq!(
        ctors.classification.constructor[0]
            .constructor
            .as_ref()
            .and_then(|c| c.name.as_deref()),
        Some("Aprilia")
    );
    assert_eq!(ctors.classification.constructor[0].points, Some(635.0));

    let teams: WorldStandingsResponseDto = serde_json::from_str(include_str!(
        "fixtures/results_v2_world_standings_teams_2026.json"
    ))
    .expect("valid v2 teams fixture");
    assert_eq!(teams.classification.team.len(), 11);
    assert_eq!(
        teams.classification.team[0].team.as_deref(),
        Some("Aprilia Racing")
    );
    assert_eq!(teams.classification.team[0].points, Some(835.0));
}

#[test]
fn deserializes_negative_category_legacy_id_sentinels_cleanly() {
    // Live Pulselive Broadcast API emits `"legacy_id": -1` on historical 500cc career steps
    // (e.g., Valentino Rossi's 2000–2001 500cc seasons).
    let rider: BroadcastRiderDto = serde_json::from_str(
        r#"{
            "id": "d6f009a8-5a57-49b1-8c68-a9c78349d500",
            "name": "Valentino",
            "surname": "Rossi",
            "career": [
                {
                    "season": 2001,
                    "number": 46,
                    "category": {
                        "id": "5a2a0bae-2060-475e-867d-3b6a34dbe370",
                        "name": "500cc",
                        "legacy_id": -1,
                        "timing_id": -1
                    }
                }
            ]
        }"#,
    )
    .expect("500cc negative legacy_id sentinel should deserialize");
    assert_eq!(rider.career.len(), 1);
    let cat = rider.career[0]
        .category
        .as_ref()
        .expect("career category present");
    assert_eq!(cat.name.as_deref(), Some("500cc"));
    assert_eq!(cat.legacy_id, None);
    assert_eq!(cat.timing_id, None);

    let res_cat: ResultsCategoryDto = serde_json::from_str(
        r#"{"id":"5a2a0bae-2060-475e-867d-3b6a34dbe370","name":"500cc","legacy_id":-1}"#,
    )
    .expect("ResultsCategoryDto with negative legacy_id should deserialize");
    assert_eq!(res_cat.legacy_id, None);
}
