//! Comprehensive offline unit and integration tests for `gpterm-core`.

use std::future::{Future, ready};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpterm_api::models::broadcast::{BroadcastEventDto, BroadcastRiderDto, BroadcastTeamDto};
use gpterm_api::models::live_timing::LiveTimingFeedDto;
use gpterm_api::models::results::{
    BmwAwardResponseDto, GridPositionDto, ResultsCategoryDto, ResultsEventDto, ResultsSessionDto,
    SeasonDto, SessionClassificationResponseDto, StandingsResponseDto, WorldStandingKind,
    WorldStandingsResponseDto,
};
use gpterm_api::{
    ApiError, ApiResult, AssetPayload, CategoryUuid, ConditionalResponse, Etag, EventUuid,
    MotoGpClient, RiderUuid, SeasonUuid, SeasonYear, SessionKind, SessionUuid,
};
use gpterm_core::{
    AppConfig, CachePolicy, CoreError, DiskCache, GridTarget, Locale, MotoGpService,
    OfficialColorPair, RgbColor, TextKey, WeekendFormat, flag_emoji_from_iso, select_latest_event,
};
use serde::de::DeserializeOwned;
use tempfile::TempDir;

fn parse_fixture<T: DeserializeOwned>(name: &str, raw: &str) -> ApiResult<T> {
    serde_json::from_str(raw).map_err(|source| ApiError::Deserialization {
        endpoint: name.to_owned(),
        source,
    })
}

#[derive(Debug, Default, Clone)]
struct FakeMotoGpClient {
    seasons_calls: Arc<AtomicUsize>,
    standings_calls: Arc<AtomicUsize>,
    grid_calls: Arc<AtomicUsize>,
    riders_calls: Arc<AtomicUsize>,
    teams_calls: Arc<AtomicUsize>,
    live_calls: Arc<AtomicUsize>,
    sessions_calls: Arc<AtomicUsize>,
    teams_category_uuids: Arc<Mutex<Vec<String>>>,
    custom_categories: Option<Vec<ResultsCategoryDto>>,
    use_2027_sessions: bool,
}

impl MotoGpClient for FakeMotoGpClient {
    fn seasons(&self) -> impl Future<Output = ApiResult<Vec<SeasonDto>>> + Send {
        self.seasons_calls.fetch_add(1, Ordering::SeqCst);
        ready(parse_fixture(
            "seasons",
            include_str!("../../gpterm-api/tests/fixtures/results_seasons.json"),
        ))
    }

    fn categories(
        &self,
        _season_uuid: &SeasonUuid,
    ) -> impl Future<Output = ApiResult<Vec<ResultsCategoryDto>>> + Send {
        if let Some(custom) = self.custom_categories.clone() {
            return ready(Ok(custom));
        }
        ready(parse_fixture(
            "categories",
            include_str!("../../gpterm-api/tests/fixtures/results_categories_2025.json"),
        ))
    }

    fn events(
        &self,
        _season_uuid: &SeasonUuid,
        _is_finished: Option<bool>,
    ) -> impl Future<Output = ApiResult<Vec<ResultsEventDto>>> + Send {
        ready(parse_fixture(
            "events",
            include_str!("../../gpterm-api/tests/fixtures/results_events_2025.json"),
        ))
    }

    fn sessions(
        &self,
        _event_uuid: &EventUuid,
        _category_uuid: &CategoryUuid,
    ) -> impl Future<Output = ApiResult<Vec<ResultsSessionDto>>> + Send {
        self.sessions_calls.fetch_add(1, Ordering::SeqCst);
        let raw = if self.use_2027_sessions {
            include_str!("../../gpterm-api/tests/fixtures/results_sessions_2027_synthetic.json")
        } else {
            include_str!("../../gpterm-api/tests/fixtures/results_sessions_2025_tha.json")
        };
        ready(parse_fixture("sessions", raw))
    }

    fn session_classification(
        &self,
        _session_uuid: &SessionUuid,
        _is_test: bool,
    ) -> impl Future<Output = ApiResult<SessionClassificationResponseDto>> + Send {
        ready(parse_fixture(
            "classification",
            include_str!("../../gpterm-api/tests/fixtures/results_classification_race_2025.json"),
        ))
    }

    fn event_grid(
        &self,
        _event_uuid: &EventUuid,
        _category_uuid: &CategoryUuid,
    ) -> impl Future<Output = ApiResult<Vec<GridPositionDto>>> + Send {
        self.grid_calls.fetch_add(1, Ordering::SeqCst);
        ready(parse_fixture(
            "grid",
            include_str!("../../gpterm-api/tests/fixtures/results_event_grid_2025.json"),
        ))
    }

    fn rider_standings(
        &self,
        _season_uuid: &SeasonUuid,
        _category_uuid: &CategoryUuid,
    ) -> impl Future<Output = ApiResult<StandingsResponseDto>> + Send {
        self.standings_calls.fetch_add(1, Ordering::SeqCst);
        ready(parse_fixture(
            "standings",
            include_str!("../../gpterm-api/tests/fixtures/results_standings_riders_2025.json"),
        ))
    }

    fn world_standings(
        &self,
        _season_uuid: &SeasonUuid,
        _category_uuid: &CategoryUuid,
        kind: WorldStandingKind,
    ) -> impl Future<Output = ApiResult<WorldStandingsResponseDto>> + Send {
        self.standings_calls.fetch_add(1, Ordering::SeqCst);
        let raw = match kind {
            WorldStandingKind::Rider => include_str!(
                "../../gpterm-api/tests/fixtures/results_v2_world_standings_riders_2026.json"
            ),
            WorldStandingKind::Constructor => include_str!(
                "../../gpterm-api/tests/fixtures/results_v2_world_standings_constructors_2026.json"
            ),
            WorldStandingKind::Team => include_str!(
                "../../gpterm-api/tests/fixtures/results_v2_world_standings_teams_2026.json"
            ),
        };
        ready(parse_fixture("v2_world_standings", raw))
    }

    fn bmw_award_standings(
        &self,
        _season_uuid: &SeasonUuid,
    ) -> impl Future<Output = ApiResult<BmwAwardResponseDto>> + Send {
        ready(parse_fixture(
            "bmwaward",
            include_str!("../../gpterm-api/tests/fixtures/results_standings_bmwaward_2025.json"),
        ))
    }

    fn live_timing_lite(&self) -> impl Future<Output = ApiResult<LiveTimingFeedDto>> + Send {
        self.live_calls.fetch_add(1, Ordering::SeqCst);
        ready(parse_fixture(
            "livetiming",
            include_str!("../../gpterm-api/tests/fixtures/live_timing_lite_2027_test.json"),
        ))
    }

    fn broadcast_events(
        &self,
        _season_year: SeasonYear,
    ) -> impl Future<Output = ApiResult<Vec<BroadcastEventDto>>> + Send {
        ready(parse_fixture(
            "broadcast_events",
            include_str!("../../gpterm-api/tests/fixtures/broadcast_events_2025.json"),
        ))
    }

    fn broadcast_event(
        &self,
        _event_uuid: &EventUuid,
    ) -> impl Future<Output = ApiResult<BroadcastEventDto>> + Send {
        ready(parse_fixture(
            "broadcast_event",
            include_str!("../../gpterm-api/tests/fixtures/broadcast_event_detail_2025.json"),
        ))
    }

    fn broadcast_riders(
        &self,
        _season_year: SeasonYear,
    ) -> impl Future<Output = ApiResult<Vec<BroadcastRiderDto>>> + Send {
        self.riders_calls.fetch_add(1, Ordering::SeqCst);
        ready(parse_fixture(
            "broadcast_riders",
            include_str!("../../gpterm-api/tests/fixtures/broadcast_riders_2025.json"),
        ))
    }

    fn broadcast_rider(
        &self,
        _rider_uuid: &RiderUuid,
    ) -> impl Future<Output = ApiResult<BroadcastRiderDto>> + Send {
        ready(parse_fixture(
            "broadcast_rider",
            include_str!("../../gpterm-api/tests/fixtures/broadcast_rider_detail.json"),
        ))
    }

    fn rider_statistics(
        &self,
        _legacy_id: u64,
    ) -> impl Future<Output = ApiResult<Vec<gpterm_api::models::broadcast::RiderSeasonStatDto>>> + Send
    {
        ready(parse_fixture(
            "rider_statistics",
            include_str!("../../gpterm-api/tests/fixtures/broadcast_rider_statistics_bulega.json"),
        ))
    }

    fn broadcast_teams(
        &self,
        category_uuid: &CategoryUuid,
        _season_year: SeasonYear,
    ) -> impl Future<Output = ApiResult<Vec<BroadcastTeamDto>>> + Send {
        self.teams_calls.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut guard) = self.teams_category_uuids.lock() {
            guard.push(category_uuid.as_str().to_owned());
        }
        ready(parse_fixture(
            "broadcast_teams",
            include_str!("../../gpterm-api/tests/fixtures/broadcast_teams_motogp_2025.json"),
        ))
    }

    fn fetch_asset(
        &self,
        url: &str,
        if_none_match: Option<&Etag>,
    ) -> impl Future<Output = ApiResult<ConditionalResponse<AssetPayload>>> + Send {
        if url.ends_with("/ES.svg") {
            if if_none_match.map(Etag::as_str) == Some("\"es-v1\"") {
                return ready(Ok(ConditionalResponse::NotModified));
            }
            return ready(Ok(ConditionalResponse::Fresh {
                data: AssetPayload {
                    bytes: bytes::Bytes::from_static(b"<svg></svg>"),
                    content_type: Some("image/svg+xml".to_owned()),
                },
                etag: Some(Etag::new("\"es-v1\"")),
            }));
        }
        ready(Err(ApiError::NotFound {
            endpoint: url.to_owned(),
        }))
    }
}

#[test]
fn detects_multi_era_weekend_formats_accurately() {
    // 2022 Historical (no Sprint)
    let sessions_2022 = vec![
        (SessionKind::FreePractice, Some(1)),
        (SessionKind::FreePractice, Some(4)),
        (SessionKind::Qualifying, Some(1)),
        (SessionKind::Qualifying, Some(2)),
        (SessionKind::WarmUp, None),
        (SessionKind::Race, None),
    ];
    let fmt_2022 = WeekendFormat::detect(2022, Some(3), false, &sessions_2022);
    assert_eq!(fmt_2022, WeekendFormat::ClassicQ1Q2);
    assert_eq!(
        fmt_2022
            .qualifying_cutoff(&SessionKind::Qualifying, Some(1))
            .expect("Q1 cutoff")
            .direct_advancers,
        2
    );
    assert_eq!(
        fmt_2022.grid_target(&SessionKind::Qualifying),
        Some(GridTarget::GrandPrixOnly)
    );

    // 2023–2026 Sprint Era v1 (Unified Sprint + GP Grid)
    let sessions_2025 = vec![
        (SessionKind::FreePractice, Some(1)),
        (SessionKind::Practice, None),
        (SessionKind::FreePractice, Some(2)),
        (SessionKind::Qualifying, Some(1)),
        (SessionKind::Qualifying, Some(2)),
        (SessionKind::Sprint, None),
        (SessionKind::WarmUp, None),
        (SessionKind::Race, None),
    ];
    let fmt_2025 = WeekendFormat::detect(2025, Some(3), false, &sessions_2025);
    assert_eq!(fmt_2025, WeekendFormat::SprintUnifiedGrid2023);
    assert_eq!(
        fmt_2025
            .qualifying_cutoff(&SessionKind::Practice, None)
            .expect("PR cutoff")
            .direct_advancers,
        10
    );
    assert_eq!(
        fmt_2025.grid_target(&SessionKind::Qualifying),
        Some(GridTarget::UnifiedSprintAndGrandPrix)
    );

    // 2027+ Sprint Era v2 (Split Sprint Qualifying + All-Rider Q1 top 12 + No MotoGP WarmUp + Sighting Laps)
    let sessions_2027 = vec![
        (SessionKind::FreePractice, Some(1)),
        (SessionKind::FreePractice, Some(2)),
        (SessionKind::SprintQualifying, None),
        (SessionKind::FreePractice, Some(3)),
        (SessionKind::Qualifying, Some(1)),
        (SessionKind::Qualifying, Some(2)),
        (SessionKind::Sprint, None),
        (SessionKind::SightingLap, None),
        (SessionKind::Race, None),
    ];
    let fmt_2027 = WeekendFormat::detect(2027, Some(3), false, &sessions_2027);
    assert_eq!(fmt_2027, WeekendFormat::SprintSplitGrid2027);
    assert_eq!(
        fmt_2027
            .qualifying_cutoff(&SessionKind::Qualifying, Some(1))
            .expect("2027 Q1 cutoff")
            .direct_advancers,
        12
    );
    assert_eq!(
        fmt_2027.grid_target(&SessionKind::SprintQualifying),
        Some(GridTarget::SprintOnly)
    );
    assert_eq!(
        fmt_2027.grid_target(&SessionKind::Qualifying),
        Some(GridTarget::GrandPrixOnly)
    );

    // MotoE Multi-Race & Official Test
    let sessions_motoe = vec![
        (SessionKind::Qualifying, Some(1)),
        (SessionKind::Race, Some(1)),
        (SessionKind::Race, Some(2)),
    ];
    assert_eq!(
        WeekendFormat::detect(2025, Some(5), false, &sessions_motoe),
        WeekendFormat::MultiRace
    );
    assert_eq!(
        WeekendFormat::detect(2027, Some(3), true, &[]),
        WeekendFormat::Test
    );
}

#[test]
fn parses_official_colors_contrast_and_country_flags() {
    let ducati_red = RgbColor::parse_hex("#ad0000").expect("valid #rrggbb");
    assert_eq!(ducati_red.to_hex(), "#ad0000");
    assert_eq!(ducati_red.contrasting_foreground(), RgbColor::WHITE);

    let vr46_yellow = RgbColor::parse_hex("e1ff00").expect("valid rrggbb without #");
    assert_eq!(vr46_yellow.contrasting_foreground(), RgbColor::DARK_TEXT);
    assert!(vr46_yellow.to_ansi_256() >= 16);

    let short_white = RgbColor::parse_hex("#fff").expect("valid #rgb");
    assert_eq!(short_white, RgbColor::WHITE);
    assert!(RgbColor::parse_hex("not-a-color").is_none());

    let pair = OfficialColorPair::from_api_hex(Some("e50000"), None).expect("auto contrast fg");
    assert_eq!(pair.foreground, RgbColor::WHITE);

    assert_eq!(flag_emoji_from_iso("ES").as_deref(), Some("🇪🇸"));
    assert_eq!(flag_emoji_from_iso("SPA").as_deref(), Some("🇪🇸"));
    assert_eq!(flag_emoji_from_iso("FRA").as_deref(), Some("🇫🇷"));
    assert_eq!(flag_emoji_from_iso("THA").as_deref(), Some("🇹🇭"));
    assert!(flag_emoji_from_iso("???").is_none());
}

#[test]
fn supports_i18n_en_and_fr_and_config_roundtrip() {
    assert_eq!("fr".parse::<Locale>(), Ok(Locale::Fr));
    assert_eq!("en".parse::<Locale>(), Ok(Locale::En));
    assert!("de".parse::<Locale>().is_err());

    assert_ne!(
        Locale::En.t(TextKey::TitleBmwAward),
        Locale::Fr.t(TextKey::TitleBmwAward)
    );
    assert!(!Locale::Fr.t(TextKey::FormatSprintSplit2027).is_empty());

    let temp = TempDir::new().expect("tempdir");
    let config_path = temp.path().join("config.toml");
    let cfg = AppConfig {
        locale: Some(Locale::Fr),
        live_poll_interval_ms: 250, // intentionally below 1000ms floor
        ..AppConfig::default()
    };
    cfg.save_to_path(&config_path).expect("save config");
    let loaded = AppConfig::load_from_path(&config_path).expect("load config");
    assert_eq!(loaded.locale, Some(Locale::Fr));
    assert_eq!(loaded.live_poll_interval_ms, 1_000);
    assert_eq!(loaded.resolve_locale(Some(Locale::En)), Locale::En);
    assert_eq!(loaded.resolve_locale(None), Locale::Fr);
}

#[test]
fn disk_cache_handles_hits_ttl_offline_refresh_info_and_clear() {
    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));

    cache
        .write_json("sample:key", &vec!["Marc", "Pecco"])
        .expect("write cache");
    let stats = cache.info().expect("cache info");
    assert_eq!(stats.entry_count, 1);
    assert!(stats.total_bytes > 0);

    let hit: Option<Vec<String>> = cache
        .read_json("sample:key", Duration::from_secs(60), CachePolicy::Normal)
        .expect("fresh hit");
    assert_eq!(hit, Some(vec!["Marc".to_owned(), "Pecco".to_owned()]));

    let bypassed: Option<Vec<String>> = cache
        .read_json(
            "sample:key",
            Duration::from_secs(60),
            CachePolicy::ForceRefresh,
        )
        .expect("refresh bypass");
    assert!(bypassed.is_none());

    let offline_hit: Option<Vec<String>> = cache
        .read_json("sample:key", Duration::ZERO, CachePolicy::OfflineOnly)
        .expect("offline ignores TTL");
    assert!(offline_hit.is_some());

    let cleared = cache.clear().expect("clear cache");
    assert_eq!(cleared.removed_entries, 1);
    assert_eq!(cache.info().expect("empty info").entry_count, 0);
}

#[tokio::test]
async fn service_caches_requests_enriches_colors_and_aggregates_standings() {
    let temp = TempDir::new().expect("tempdir");
    let fake = FakeMotoGpClient::default();
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let service = MotoGpService::new(fake.clone(), cache.clone(), CachePolicy::Normal);

    // First call hits fake API; second call is served from DiskCache
    let standings1 = service
        .rider_standings(Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("rider standings");
    let standings2 = service
        .rider_standings(Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("cached rider standings");
    assert_eq!(standings1.rows.len(), 6);
    assert_eq!(standings1.rows[0].points, standings2.rows[0].points);
    assert_eq!(fake.standings_calls.load(Ordering::SeqCst), 1);

    // BMW Award + Teams + Constructors
    let bmw = service
        .bmw_award_standings(Some(SeasonYear::new(2025)))
        .await
        .expect("bmw award");
    assert_eq!(bmw.rows.len(), 4);
    assert_eq!(bmw.rows[0].points, 351.0);

    let teams = service
        .team_standings(Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("team standings");
    assert!(!teams.is_derived);
    assert_eq!(teams.rows[0].name, "Aprilia Racing");
    assert_eq!(teams.rows[0].points, 835.0);

    let ctors = service
        .constructor_standings(Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("constructor standings");
    assert!(!ctors.is_derived);
    assert_eq!(ctors.rows[0].name, "Aprilia");
    assert_eq!(ctors.rows[0].points, 635.0);

    // Event detail (2025 explicit & default latest) & Session classification
    let detail = service
        .event_detail(Some("THA"), Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("event detail");
    assert_eq!(detail.weekend_format, WeekendFormat::SprintUnifiedGrid2023);
    assert_eq!(detail.sessions.len(), 8);
    assert_eq!(detail.starting_grid.len(), 4);
    assert!(detail.flag_image_url.is_some());

    let latest_detail = service
        .event_detail(None, Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("default latest event detail");
    assert!(!latest_detail.event.short_name.is_empty());

    let cls = service
        .session_classification(
            "RAC",
            Some("THA"),
            Some(SeasonYear::new(2025)),
            Some("motogp"),
        )
        .await
        .expect("race classification");
    assert_eq!(cls.rows.len(), 5);

    let default_cls = service
        .session_classification("RAC", None, Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("default latest event session classification");
    assert_eq!(default_cls.rows.len(), 5);

    // Live timing (including NC rider with upstream pos: -1 mapped to None)
    let live = service.live_timing().await.expect("live timing");
    assert_eq!(live.riders.len(), 5);
    assert_eq!(live.session_name.as_deref(), Some("Session 2"));
    assert_eq!(live.date_formatted.as_deref(), Some("13:20 - 01/12/2026"));
    assert_eq!(live.total_laps, None);
    assert!(live.riders[0].color.is_some());
    assert_eq!(live.riders[0].bike_name.as_deref(), Some("Honda"));
    assert_eq!(live.riders[0].best_lap_num, Some(27));
    assert_eq!(live.riders[0].laps, Some(33));
    assert_eq!(live.riders[0].track_status.as_deref(), Some("B"));
    assert_eq!(live.riders[4].position, None);
    assert_eq!(live.riders[4].best_lap_num, None);
    assert_eq!(live.riders[4].status.as_deref(), Some("NC"));

    // Offline service works on cached 2025 BMW Award, but fails cleanly on uncached live timing
    let offline_service = MotoGpService::new(fake, cache, CachePolicy::OfflineOnly);
    let offline_bmw = offline_service
        .bmw_award_standings(Some(SeasonYear::new(2025)))
        .await
        .expect("offline cached BMW award");
    assert_eq!(offline_bmw.rows.len(), 4);
    let live_err = offline_service
        .live_timing()
        .await
        .expect_err("live timing cannot run offline");
    assert!(matches!(live_err, CoreError::OfflineCacheMiss { .. }));
}

#[tokio::test]
async fn service_handles_2027_split_sprint_and_gp_weekend_format() {
    let temp = TempDir::new().expect("tempdir");
    let fake = FakeMotoGpClient {
        use_2027_sessions: true,
        ..FakeMotoGpClient::default()
    };
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let service = MotoGpService::new(fake, cache, CachePolicy::Normal);

    let detail = service
        .event_detail(Some("THA"), Some(SeasonYear::new(2027)), Some("motogp"))
        .await
        .expect("2027 event detail");
    assert_eq!(detail.weekend_format, WeekendFormat::SprintSplitGrid2027);
    assert!(
        detail
            .sessions
            .iter()
            .any(|s| s.grid_target == Some(GridTarget::SprintOnly))
    );
    assert!(detail.sessions.iter().any(|s| {
        s.short_label == "Q1"
            && s.qualifying_cutoff
                .as_ref()
                .is_some_and(|c| c.direct_advancers == 12)
    }));
}

#[test]
fn selects_latest_event_prioritizing_live_then_latest_past_then_next_upcoming() {
    use chrono::NaiveDate;
    use gpterm_core::domain::EventSummary;

    let make_event =
        |code: &str, start: &str, end: &str, status: &str, is_test: bool| EventSummary {
            id: EventUuid::new(code),
            broadcast_id: None,
            short_name: code.to_owned(),
            name: code.to_owned(),
            circuit_name: String::new(),
            country_name: String::new(),
            country_iso: None,
            flag_emoji: None,
            date_start: Some(start.to_owned()),
            date_end: Some(end.to_owned()),
            is_test,
            status: Some(status.to_owned()),
            categories: Vec::new(),
        };

    let today = NaiveDate::from_ymd_opt(2025, 4, 15).expect("valid date");

    // 1. LIVE event takes precedence over finished events
    let with_live = vec![
        make_event("THA", "2025-02-28", "2025-03-02", "FINISHED", false),
        make_event("QAT", "2025-04-11", "2025-04-13", "LIVE", false),
        make_event("SPA", "2025-04-25", "2025-04-27", "NOT-STARTED", false),
    ];
    assert_eq!(
        select_latest_event(&with_live, today).map(|e| e.short_name.as_str()),
        Some("QAT")
    );

    // 2. Latest finished/started event when none is LIVE
    let past_and_future = vec![
        make_event("THA", "2025-02-28", "2025-03-02", "FINISHED", false),
        make_event("ARG", "2025-03-14", "2025-03-16", "FINISHED", false),
        make_event("SPA", "2025-04-25", "2025-04-27", "NOT-STARTED", false),
    ];
    assert_eq!(
        select_latest_event(&past_and_future, today).map(|e| e.short_name.as_str()),
        Some("ARG")
    );

    // 3. Earliest upcoming event when nothing in the season has started yet
    let all_future = vec![
        make_event("SPA", "2025-04-25", "2025-04-27", "NOT-STARTED", false),
        make_event("FRA", "2025-05-09", "2025-05-11", "NOT-STARTED", false),
    ];
    assert_eq!(
        select_latest_event(&all_future, today).map(|e| e.short_name.as_str()),
        Some("SPA")
    );
}

#[test]
fn normalizes_pulselive_internal_classification_status_codes() {
    use gpterm_core::domain::normalize_classification_status;

    assert_eq!(
        normalize_classification_status(Some("INSTND")).as_deref(),
        Some("CL")
    );
    assert_eq!(
        normalize_classification_status(Some("OUTSTND")).as_deref(),
        Some("DNF")
    );
    assert_eq!(
        normalize_classification_status(Some("NOTFINISHFIRST")).as_deref(),
        Some("DNF")
    );
    assert_eq!(
        normalize_classification_status(Some("NOTCLASSIFIED")).as_deref(),
        Some("NC")
    );
    assert_eq!(
        normalize_classification_status(Some("DNS")).as_deref(),
        Some("DNS")
    );
    assert_eq!(normalize_classification_status(Some("")), None);
}

#[tokio::test]
async fn caches_binary_visual_assets_with_etag_304_and_populates_track_weather() {
    let temp = TempDir::new().expect("tempdir");
    let fake = FakeMotoGpClient::default();
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let service = MotoGpService::new(fake.clone(), cache.clone(), CachePolicy::Normal);

    // Track weather structured fields parsed from real 2025 THA sessions fixture
    let detail = service
        .event_detail(Some("THA"), Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("event detail");
    let race = detail
        .sessions
        .iter()
        .find(|s| s.short_label == "RAC")
        .expect("race session");
    let weather = race.weather.as_ref().expect("race track weather");
    assert_eq!(weather.track.as_deref(), Some("Dry"));
    assert_eq!(weather.air_temp.as_deref(), Some("36°"));
    assert_eq!(weather.ground_temp.as_deref(), Some("50°"));
    assert_eq!(weather.humidity.as_deref(), Some("41%"));
    assert_eq!(weather.icon(), "⛅");

    // First binary asset fetch writes to DiskCache
    let url = "https://photos.motogp.com/countries/flags/iso2/ES.svg";
    let first = service.fetch_asset_cached(url).await.expect("fresh asset");
    assert_eq!(first.bytes, b"<svg></svg>");
    assert_eq!(first.etag.as_ref().map(Etag::as_str), Some("\"es-v1\""));

    // ForceRefresh sends If-None-Match and handles 304 Not Modified cleanly
    let refresh_svc = MotoGpService::new(fake.clone(), cache.clone(), CachePolicy::ForceRefresh);
    let revalidated = refresh_svc
        .fetch_asset_cached(url)
        .await
        .expect("304 revalidated asset");
    assert_eq!(revalidated.bytes, b"<svg></svg>");

    // OfflineOnly serves cached asset cleanly
    let offline_svc = MotoGpService::new(fake, cache, CachePolicy::OfflineOnly);
    let offline = offline_svc
        .fetch_asset_cached(url)
        .await
        .expect("offline cached asset");
    assert_eq!(offline.bytes, b"<svg></svg>");
}

#[test]
fn formats_countdown_omitting_leading_zero_units_and_selects_next_upcoming_session() {
    use chrono::{TimeZone, Utc};
    use gpterm_api::models::broadcast::{
        BroadcastCategoryDto, BroadcastEventDto, EventBroadcastSlotDto,
    };
    use gpterm_core::{
        Locale, UpcomingSchedule, format_countdown, select_next_upcoming_from_broadcast_events,
    };

    // Omitting leading zero units (EN & FR)
    assert_eq!(format_countdown(45, Locale::En), "45s");
    assert_eq!(format_countdown(3 * 60 + 8, Locale::En), "03m 08s");
    assert_eq!(
        format_countdown(4 * 3600 + 12 * 60 + 5, Locale::Fr),
        "04h 12m 05s"
    );
    assert_eq!(
        format_countdown(2 * 86_400 + 5 * 3600 + 3 * 60 + 9, Locale::Fr),
        "2j 05h 03m 09s"
    );
    assert_eq!(
        format_countdown(30 * 86_400 + 2 * 86_400 + 10, Locale::En),
        "1mo 2d 00h 00m 10s"
    );

    let now = Utc
        .with_ymd_and_hms(2026, 12, 2, 12, 0, 0)
        .single()
        .expect("valid utc");

    // 1. Next session in the same event across categories (picks Moto3 FP1 over later MotoGP FP1)
    let events = vec![BroadcastEventDto {
        name: Some("PT Grand Prix of Thailand".to_owned()),
        shortname: Some("THA".to_owned()),
        date_start: Some("2026-12-02T09:00:00+00:00".to_owned()),
        broadcasts: vec![
            EventBroadcastSlotDto {
                shortname: Some("PRESS".to_owned()),
                slot_type: Some("MEDIA".to_owned()),
                kind: Some("PRESS".to_owned()),
                date_start: Some("2026-12-02T12:15:00+00:00".to_owned()),
                ..EventBroadcastSlotDto::default()
            },
            EventBroadcastSlotDto {
                shortname: Some("FP1".to_owned()),
                slot_type: Some("SPORT".to_owned()),
                date_start: Some("2026-12-02T14:00:00+00:00".to_owned()),
                date_end: Some("2026-12-02T14:45:00+00:00".to_owned()),
                category: Some(BroadcastCategoryDto {
                    name: Some("MotoGP".to_owned()),
                    ..BroadcastCategoryDto::default()
                }),
                ..EventBroadcastSlotDto::default()
            },
            EventBroadcastSlotDto {
                shortname: Some("FP1".to_owned()),
                slot_type: Some("SPORT".to_owned()),
                date_start: Some("2026-12-02T13:00:00+00:00".to_owned()),
                date_end: Some("2026-12-02T13:35:00+00:00".to_owned()),
                category: Some(BroadcastCategoryDto {
                    name: Some("Moto3".to_owned()),
                    ..BroadcastCategoryDto::default()
                }),
                ..EventBroadcastSlotDto::default()
            },
        ],
        ..BroadcastEventDto::default()
    }];

    let next_same = select_next_upcoming_from_broadcast_events(&events, Some("THA"), now)
        .expect("next same event slot");
    assert!(!next_same.is_next_event);
    assert_eq!(next_same.category_name.as_deref(), Some("Moto3"));
    assert_eq!(next_same.session_label.as_deref(), Some("FP1"));
    assert_eq!(next_same.seconds_until_start(now), Some(3600));
    assert!(!next_same.is_in_live_window(now));

    let t_minus_1m = Utc
        .with_ymd_and_hms(2026, 12, 2, 12, 59, 0)
        .single()
        .expect("valid utc");
    assert!(next_same.is_in_live_window(t_minus_1m));

    // 2. When event differs from current live event, flags `is_next_event = true`
    let next_other = select_next_upcoming_from_broadcast_events(&events, Some("VC1"), now)
        .expect("next different event");
    assert!(next_other.is_next_event);
    assert_eq!(next_other.event_name, "PT Grand Prix of Thailand");

    // 3. Date-only fallback when no broadcast slots are published yet
    let future_only = vec![BroadcastEventDto {
        name: Some("Qatar Grand Prix".to_owned()),
        shortname: Some("QAT".to_owned()),
        date_start: Some("2027-03-05".to_owned()),
        ..BroadcastEventDto::default()
    }];
    let next_ev: UpcomingSchedule =
        select_next_upcoming_from_broadcast_events(&future_only, Some("VC1"), now)
            .expect("future event");
    assert!(next_ev.is_next_event);
    assert_eq!(next_ev.session_label, None);
    assert!(next_ev.seconds_until_start(now).is_some());
}

#[test]
fn formats_local_24h_times_with_automatic_year_and_classifies_live_session_state() {
    use chrono::{TimeZone, Utc};
    use gpterm_api::SessionKind;
    use gpterm_core::domain::LiveTimingSnapshot;
    use gpterm_core::{LiveSessionState, UpcomingSchedule};

    let now = Utc
        .with_ymd_and_hms(2026, 12, 2, 12, 0, 0)
        .single()
        .expect("valid utc");

    let same_year = UpcomingSchedule {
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
        end_iso: None,
    };
    let same_start = same_year
        .formatted_local_start_at(now)
        .expect("same-year start");
    assert!(same_start.contains('h'));
    assert!(!same_start.contains(':'));
    assert!(!same_start.contains("/2026"));

    let same_resume = same_year
        .formatted_local_resume_time_at(now)
        .expect("same-year resume");
    assert!(same_resume.contains('h'));
    assert!(!same_resume.contains(':'));
    assert!(!same_resume.contains("/2026"));

    let next_year = UpcomingSchedule {
        is_next_event: true,
        event_name: "SHAKEDOWN TEST".to_owned(),
        event_short_name: Some("MY1".to_owned()),
        country_iso: Some("MY".to_owned()),
        flag_emoji: Some("🇲🇾".to_owned()),
        circuit_name: Some("Sepang".to_owned()),
        event_categories: vec!["MotoGP".to_owned()],
        category_name: None,
        session_label: None,
        start_iso: Some("2027-01-29T00:00:00+00:00".to_owned()),
        end_iso: None,
    };
    let next_start = next_year
        .formatted_local_start_at(now)
        .expect("next-year start");
    assert!(next_start.contains("/2027 "));
    assert!(next_start.contains('h'));
    assert!(!next_start.contains(':'));

    let next_resume = next_year
        .formatted_local_resume_time_at(now)
        .expect("next-year resume");
    assert!(next_resume.contains("/2027 "));
    assert!(next_resume.contains('h'));

    let mut snap = LiveTimingSnapshot {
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
        date_formatted: None,
        total_laps: None,
        remaining: None,
        country_iso: None,
        flag_emoji: None,
        circuit_asset_url: None,
        circuit_specs: None,
        weather: None,
        active_schedule_slot: None,
        next_up: None,
        riders: Vec::new(),
    };
    assert_eq!(snap.session_state(), LiveSessionState::Live);
    snap.status_code = Some("R".to_owned());
    assert_eq!(snap.session_state(), LiveSessionState::RedFlag);
    snap.status_code = Some("I".to_owned());
    assert_eq!(snap.session_state(), LiveSessionState::Interrupted);
    snap.status_code = Some("D".to_owned());
    assert_eq!(snap.session_state(), LiveSessionState::Delayed);
    snap.status_code = Some("F".to_owned());
    snap.is_live = false;
    assert_eq!(snap.session_state(), LiveSessionState::Finished);
}

#[test]
fn formats_dual_client_and_track_local_times_including_colonless_broadcast_offsets() {
    use chrono::{TimeZone, Utc};
    use gpterm_core::format_dual_time_at;

    let now_2026 = Utc
        .with_ymd_and_hms(2026, 12, 2, 12, 0, 0)
        .single()
        .expect("valid utc");

    // Pulselive Broadcast `+0700` without a colon (Thailand GP)
    let tha = format_dual_time_at("2027-02-28T09:00:00+0700", now_2026)
        .expect("parses +0700 without colon");
    assert_eq!(tha.track_time, "28/02/2027 09h00");
    assert_eq!(tha.track_utc_offset, "UTC+7");
    assert!(tha.client_time.contains("/2027 "));
    assert!(tha.client_time.contains('h'));
    assert!(tha.client_utc_offset.starts_with("UTC"));

    // Explicit extreme offset (+14:00) guaranteed different from typical local timezones
    let extreme =
        format_dual_time_at("2027-01-29T18:00:00+14:00", now_2026).expect("parses +14:00 offset");
    assert_eq!(extreme.track_time, "29/01/2027 18h00");
    assert_eq!(extreme.track_utc_offset, "UTC+14");
    if !extreme.same_offset {
        let compact_fr = extreme.compact_banner("circuit");
        assert!(compact_fr.contains(" • "));
        assert!(compact_fr.ends_with(" circuit"));
    }
}

#[test]
fn classifies_non_classified_rider_groups_deterministically() {
    use gpterm_core::{NonClassifiedGroup, classify_rider_group};

    assert_eq!(classify_rider_group(Some(1), Some("CL")), None);
    assert_eq!(classify_rider_group(Some(15), None), None);
    assert_eq!(
        classify_rider_group(None, Some("DNF")),
        Some(NonClassifiedGroup::Dnf)
    );
    assert_eq!(
        classify_rider_group(None, Some("OUTSTND")),
        Some(NonClassifiedGroup::Dnf)
    );
    assert_eq!(
        classify_rider_group(None, Some("NC")),
        Some(NonClassifiedGroup::NotClassified)
    );
    assert_eq!(
        classify_rider_group(None, None),
        Some(NonClassifiedGroup::NotClassified)
    );
    assert_eq!(
        classify_rider_group(None, Some("DNS")),
        Some(NonClassifiedGroup::Dns)
    );
    assert_eq!(
        classify_rider_group(None, Some("DSQ")),
        Some(NonClassifiedGroup::Dsq)
    );
}

#[test]
fn selects_current_status_event_and_extracts_circuit_specs() {
    use chrono::NaiveDate;
    use gpterm_api::EventUuid;
    use gpterm_api::models::broadcast::{BroadcastCircuitDto, BroadcastEventDto, CircuitTrackDto};
    use gpterm_api::models::common::MeasurementUnitsDto;
    use gpterm_core::domain::EventSummary;
    use gpterm_core::{extract_circuit_specs, select_latest_event};

    let events = vec![
        EventSummary {
            id: EventUuid::new("ev-past"),
            broadcast_id: None,
            short_name: "THA".to_owned(),
            name: "Thailand GP".to_owned(),
            circuit_name: "Chang".to_owned(),
            country_name: "Thailand".to_owned(),
            country_iso: Some("TH".to_owned()),
            flag_emoji: Some("🇹🇭".to_owned()),
            date_start: Some("2026-03-01".to_owned()),
            date_end: Some("2026-03-03".to_owned()),
            is_test: false,
            status: Some("FINISHED".to_owned()),
            categories: Vec::new(),
        },
        EventSummary {
            id: EventUuid::new("ev-current"),
            broadcast_id: None,
            short_name: "ARG".to_owned(),
            name: "Argentina GP".to_owned(),
            circuit_name: "Termas".to_owned(),
            country_name: "Argentina".to_owned(),
            country_iso: Some("AR".to_owned()),
            flag_emoji: Some("🇦🇷".to_owned()),
            date_start: Some("2026-03-14".to_owned()),
            date_end: Some("2026-03-16".to_owned()),
            is_test: false,
            status: Some("CURRENT".to_owned()),
            categories: Vec::new(),
        },
    ];
    let today = NaiveDate::from_ymd_opt(2026, 3, 15).expect("valid date");
    let chosen = select_latest_event(&events, today).expect("select CURRENT event");
    assert_eq!(chosen.short_name, "ARG");

    let bc_event = BroadcastEventDto {
        circuit: Some(BroadcastCircuitDto {
            name: Some("Circuit de Barcelona-Catalunya".to_owned()),
            constructed: Some(1991),
            tracks: vec![CircuitTrackDto {
                is_active: Some(true),
                length_units: Some(MeasurementUnitsDto {
                    meters: Some(4657.0),
                    kilometers: Some(4.66),
                    ..MeasurementUnitsDto::default()
                }),
                width: Some("12".to_owned()),
                longest_straight: Some("1047".to_owned()),
                left_corners: Some("6".to_owned()),
                right_corners: Some("8".to_owned()),
                ..CircuitTrackDto::default()
            }],
            ..BroadcastCircuitDto::default()
        }),
        ..BroadcastEventDto::default()
    };

    let specs = extract_circuit_specs(&bc_event).expect("extract specs");
    assert_eq!(specs.length_m, Some(4657));
    assert_eq!(specs.width_m, Some(12));
    assert_eq!(specs.longest_straight_m, Some(1047));
    assert_eq!(specs.left_corners, Some(6));
    assert_eq!(specs.right_corners, Some(8));
    assert_eq!(specs.total_corners(), Some(14));
    assert_eq!(specs.constructed, Some(1991));
}

#[tokio::test]
async fn records_api_and_cache_request_traces_in_developer_mode_tracer() {
    use gpterm_core::RequestSource;

    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let service = MotoGpService::new(FakeMotoGpClient::default(), cache, CachePolicy::default());

    // 1. First seasons call hits HTTP 200
    let _ = service.seasons().await.expect("seasons fresh");
    // 2. Second seasons call hits local disk cache
    let _ = service.seasons().await.expect("seasons cached");
    // 3. Live timing hits timing-gateway directly
    let _ = service.live_timing().await.expect("live timing");
    // 4. Asset download: first 200, second 304 Not Modified, third 404 error
    let _ = service
        .fetch_asset_cached("https://resources.motogp.pulselive.com/flags/ES.svg")
        .await
        .expect("es flag fresh");
    let _ = service
        .fetch_asset_cached("https://resources.motogp.pulselive.com/flags/ES.svg")
        .await
        .expect("es flag cached or 304");
    let _ = service
        .fetch_asset_cached("https://resources.motogp.pulselive.com/flags/ZZ.svg")
        .await;

    let traces = service.tracer().snapshot();
    assert!(traces.len() >= 5);
    assert!(traces.iter().any(|t| {
        t.endpoint == "/motogp/v1/results/seasons"
            && t.source == RequestSource::HttpOk
            && t.status_label == "HTTP 200"
    }));
    assert!(traces.iter().any(|t| {
        t.endpoint == "/motogp/v1/results/seasons"
            && t.source == RequestSource::CacheHit
            && t.status_label == "CACHE"
    }));
    assert!(traces.iter().any(|t| {
        t.endpoint == "/motogp/v1/timing-gateway/livetiming-lite"
            && t.source == RequestSource::HttpOk
    }));
    assert!(traces.iter().any(|t| {
        t.endpoint.ends_with("/flags/ZZ.svg")
            && t.source == RequestSource::Error
            && t.status_label == "HTTP 404"
    }));
}

#[test]
fn materializes_cached_assets_with_proper_extensions_for_os_viewer() {
    use gpterm_core::CachedAsset;

    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));

    let png_asset = CachedAsset {
        bytes: vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3],
        content_type: None,
        etag: None,
    };
    let png_path = cache
        .materialize_asset_file(
            "https://resources.motogp.pulselive.com/riders/93",
            &png_asset,
        )
        .expect("materialize png");
    assert_eq!(png_path.extension().and_then(|e| e.to_str()), Some("png"));
    assert_eq!(std::fs::read(&png_path).expect("read png"), png_asset.bytes);

    let jpg_asset = CachedAsset {
        bytes: vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10],
        content_type: Some("image/jpeg".to_owned()),
        etag: None,
    };
    let jpg_path = cache
        .materialize_asset_file(
            "https://resources.motogp.pulselive.com/teams/duc",
            &jpg_asset,
        )
        .expect("materialize jpg");
    assert_eq!(jpg_path.extension().and_then(|e| e.to_str()), Some("jpg"));

    let svg_asset = CachedAsset {
        bytes: b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>".to_vec(),
        content_type: Some("image/svg+xml".to_owned()),
        etag: None,
    };
    let svg_path = cache
        .materialize_asset_file(
            "https://resources.motogp.pulselive.com/circuits/info.svg",
            &svg_asset,
        )
        .expect("materialize svg");
    assert_eq!(svg_path.extension().and_then(|e| e.to_str()), Some("svg"));

    // Calling again with identical bytes returns the same path cleanly
    let svg_path_again = cache
        .materialize_asset_file(
            "https://resources.motogp.pulselive.com/circuits/info.svg",
            &svg_asset,
        )
        .expect("idempotent materialize");
    assert_eq!(svg_path, svg_path_again);
}

#[tokio::test]
async fn fetches_rider_and_team_previous_championship_history_handling_gaps_and_sponsors() {
    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let service = MotoGpService::new(FakeMotoGpClient::default(), cache, CachePolicy::Normal);

    // 1. Rider history (Nicolò Bulega fixture):
    // Before 2027 -> skips zero-start 2026 reserve row, keeps 2025 MotoGP (P27),
    // bridges the multi-year WorldSBK gap cleanly to 2021 Moto2 (P26, 12.5 pts) & 2020 Moto2 (P20).
    let history = service
        .rider_championship_history(8756, SeasonYear::new(2027), 3)
        .await
        .expect("rider history");
    assert_eq!(history.len(), 3);
    assert_eq!(history[0].season_year, SeasonYear::new(2025));
    assert_eq!(history[0].category_slug, "motogp");
    assert_eq!(history[0].position, Some(27));
    assert_eq!(history[1].season_year, SeasonYear::new(2021));
    assert_eq!(history[1].category_slug, "moto2");
    assert_eq!(history[1].position, Some(26));
    assert!((history[1].points - 12.5).abs() < f64::EPSILON);
    assert_eq!(history[2].season_year, SeasonYear::new(2020));
    assert_eq!(history[2].category_slug, "moto2");
    assert_eq!(history[2].position, Some(20));

    // 2. Team history matches across previous seasons (even across sponsor variations & legacy_id)
    let team_hist = service
        .team_championship_history(
            "Aprilia Racing",
            None,
            Some("motogp"),
            SeasonYear::new(2027),
            3,
        )
        .await
        .expect("team history");
    assert!(!team_hist.is_empty());
    assert_eq!(team_hist[0].category_slug, "motogp");
    assert!(team_hist[0].position.is_some());
    assert_eq!(team_hist[0].matched_name.as_deref(), Some("Aprilia Racing"));

    // 3. Seasonal riders roster is built from `/teams` (respecting `seasonYear`) with team colors
    let (_, riders_2025) = service
        .riders(Some(SeasonYear::new(2025)), Some("motogp"))
        .await
        .expect("seasonal riders from teams");
    assert!(!riders_2025.is_empty());
    assert!(riders_2025.iter().all(|r| r.team_name.is_some()));
}

#[test]
fn parse_hex_never_panics_on_multibyte_utf8_inputs() {
    for malformed in [
        "—", "#—", "€", "#€", "aééa", "#aééa", "€€", "#€€", "ééé", "😀ab",
    ] {
        assert_eq!(
            RgbColor::parse_hex(malformed),
            None,
            "malformed UTF-8 color '{malformed}' must return None without panicking"
        );
    }
    assert_eq!(
        RgbColor::parse_hex("#e10600"),
        Some(RgbColor::new(225, 6, 0))
    );
    assert_eq!(RgbColor::parse_hex("0f8"), Some(RgbColor::new(0, 255, 136)));
}

fn sample_thai_broadcast_events() -> Vec<gpterm_api::models::broadcast::BroadcastEventDto> {
    use gpterm_api::models::broadcast::{
        BroadcastCategoryDto, BroadcastEventDto, EventBroadcastSlotDto,
    };

    vec![BroadcastEventDto {
        name: Some("PT Grand Prix of Thailand".to_owned()),
        shortname: Some("THA".to_owned()),
        broadcasts: vec![
            EventBroadcastSlotDto {
                shortname: Some("FP1".to_owned()),
                slot_type: Some("SPORT".to_owned()),
                date_start: Some("2027-03-02T14:00:00+00:00".to_owned()),
                date_end: Some("2027-03-02T14:45:00+00:00".to_owned()),
                category: Some(BroadcastCategoryDto {
                    name: Some("MotoGP".to_owned()),
                    ..BroadcastCategoryDto::default()
                }),
                ..EventBroadcastSlotDto::default()
            },
            EventBroadcastSlotDto {
                shortname: Some("PR".to_owned()),
                slot_type: Some("SPORT".to_owned()),
                date_start: Some("2027-03-02T18:00:00+00:00".to_owned()),
                date_end: Some("2027-03-02T19:00:00+00:00".to_owned()),
                category: Some(BroadcastCategoryDto {
                    name: Some("MotoGP".to_owned()),
                    ..BroadcastCategoryDto::default()
                }),
                ..EventBroadcastSlotDto::default()
            },
        ],
        ..BroadcastEventDto::default()
    }]
}

#[test]
fn live_polling_stays_awake_past_scheduled_start_and_sleeps_when_slot_confirmed_finished() {
    use chrono::{TimeZone, Utc};
    use gpterm_core::domain::{LiveRiderRow, LiveTimingSnapshot};

    let events = sample_thai_broadcast_events();
    let utc = |h, m, s| {
        Utc.with_ymd_and_hms(2027, 3, 2, h, m, s)
            .single()
            .expect("utc")
    };

    // 1. At T-3m (13:57): outside active window -> Standby
    assert!(
        gpterm_core::select_active_sport_slot_from_broadcast_events(
            &events,
            Some("THA"),
            utc(13, 57, 0)
        )
        .is_none()
    );

    // 2. At T-1m (13:59): inside wake-up lead [13:58..15:00] -> Awake
    let active_pre = gpterm_core::select_active_sport_slot_from_broadcast_events(
        &events,
        Some("THA"),
        utc(13, 59, 0),
    )
    .expect("active slot at T-1m");
    assert_eq!(active_pre.session_label.as_deref(), Some("FP1"));

    // 3. At T+5s (14:00:05): `next_up` already jumped to PR (18:00), while Gateway still shows
    // previous session (Moto3 FP1 FINISHED). Active slot MUST keep polling awake!
    let t_plus_5s = utc(14, 0, 5);
    let next_at_t5 =
        gpterm_core::select_next_upcoming_from_broadcast_events(&events, Some("THA"), t_plus_5s)
            .expect("next slot jumps to PR");
    assert_eq!(next_at_t5.session_label.as_deref(), Some("PR"));
    assert!(!next_at_t5.is_in_live_window(t_plus_5s));

    let active_at_t5 = gpterm_core::select_active_sport_slot_from_broadcast_events(
        &events,
        Some("THA"),
        t_plus_5s,
    )
    .expect("FP1 active slot remains open at T+5s");
    assert_eq!(active_at_t5.session_label.as_deref(), Some("FP1"));

    let mut snap = LiveTimingSnapshot {
        category: "Moto3".to_owned(),
        event_name: "PT Grand Prix of Thailand".to_owned(),
        event_short_name: Some("THA".to_owned()),
        season_year: Some(SeasonYear::new(2027)),
        circuit_name: "Chang".to_owned(),
        session_shortname: "FP1".to_owned(),
        session_name: None,
        session_kind: SessionKind::FreePractice,
        is_live: false,
        status_code: Some("F".to_owned()),
        date_formatted: None,
        total_laps: None,
        remaining: None,
        country_iso: Some("TH".to_owned()),
        flag_emoji: Some("🇹🇭".to_owned()),
        circuit_asset_url: None,
        circuit_specs: None,
        weather: None,
        active_schedule_slot: Some(active_at_t5.clone()),
        next_up: Some(next_at_t5),
        riders: Vec::new(),
    };
    assert!(
        snap.should_poll_live_at(t_plus_5s),
        "must NOT fall back to standby at T+5s when delayed session has not started"
    );

    // 4. Even if Gateway pre-populates MotoGP FP1 header with 0 laps, `"0.000"` placeholder
    // lap times (as emitted in real Pulselive payloads), and status "F" at T+5s -> stay awake!
    snap.category = "MotoGP".to_owned();
    snap.riders = vec![LiveRiderRow {
        position: None,
        rider_number: "93".to_owned(),
        rider_name: "Marc MARQUEZ".to_owned(),
        nation: Some("ESP".to_owned()),
        flag_emoji: None,
        team_name: None,
        bike_name: None,
        best_lap: Some("0.000".to_owned()),
        best_lap_num: None,
        last_lap: Some("0.000".to_owned()),
        laps: Some(0),
        gap_first: Some("0.000".to_owned()),
        gap_prev: Some("0.000".to_owned()),
        status: Some("NC".to_owned()),
        track_status: None,
        on_pit: true,
        color: None,
    }];
    assert!(!snap.has_recorded_lap_activity());
    assert!(
        snap.should_poll_live_at(t_plus_5s),
        "pre-populated 0-lap grid with '0.000' placeholders at T+5s must keep polling"
    );

    // 5. Once MotoGP FP1 finishes with recorded laps (e.g., at 14:44) -> drops cleanly to Standby
    snap.riders[0].laps = Some(18);
    snap.riders[0].best_lap = Some("1'29.102".to_owned());
    assert!(
        !snap.should_poll_live_at(utc(14, 44, 0)),
        "confirmed FINISHED session with laps drops cleanly to standby"
    );

    // 6. And after scheduled end (14:46) with matching slot FINISHED -> Standby even without riders
    snap.riders.clear();
    assert!(!snap.should_poll_live_at(utc(14, 46, 0)));
}

#[tokio::test]
async fn disk_cache_handles_concurrent_writes_and_touch_without_enoent_or_corruption() {
    use gpterm_core::CachedAsset;

    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));

    // 1. Concurrent JSON writes to the exact same key (reproduces cold startup Metadata + View race)
    let mut handles = Vec::new();
    for worker in 0..16_usize {
        let c = cache.clone();
        handles.push(tokio::spawn(async move {
            for iter in 0..25_usize {
                let payload = vec![format!("worker-{worker}-iter-{iter}"); 32];
                c.write_json("results:seasons", &payload)
                    .expect("concurrent write_json must never fail with ENOENT or corruption");
                let read: Option<Vec<String>> = c
                    .read_json(
                        "results:seasons",
                        Duration::from_secs(60),
                        CachePolicy::Normal,
                    )
                    .expect("concurrent read_json must succeed");
                assert!(read.is_some());
            }
        }));
    }
    for h in handles {
        h.await.expect("writer task");
    }

    // 2. Concurrent touch_asset + read_asset on the same URL must never observe truncated meta JSON
    let url = "https://photos.motogp.com/circuits/val.svg";
    let asset = CachedAsset {
        bytes: b"<svg></svg>".to_vec(),
        content_type: Some("image/svg+xml".to_owned()),
        etag: Some(Etag::new("\"v1\"")),
    };
    cache.write_asset(url, &asset).expect("seed asset");

    let mut asset_handles = Vec::new();
    for _ in 0..8 {
        let c = cache.clone();
        let a = asset.clone();
        asset_handles.push(tokio::spawn(async move {
            for _ in 0..30 {
                c.touch_asset(url, &a).expect("atomic touch_asset");
                let lookup = c
                    .read_asset(url, Duration::from_secs(60), CachePolicy::Normal)
                    .expect("concurrent read_asset");
                assert!(matches!(lookup, gpterm_core::AssetCacheLookup::Fresh(_)));
            }
        }));
    }
    for h in asset_handles {
        h.await.expect("asset task");
    }
}

#[tokio::test]
async fn live_timing_poll_does_not_fetch_event_grid_or_rider_roster_every_tick() {
    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let client = FakeMotoGpClient::default();
    let service = MotoGpService::new(client.clone(), cache, CachePolicy::Normal);

    for _ in 0..3 {
        let snap = service.live_timing().await.expect("live timing poll");
        assert!(!snap.event_name.is_empty());
        assert_eq!(snap.season_year, Some(SeasonYear::new(2027)));
    }

    assert_eq!(client.live_calls.load(Ordering::SeqCst), 3);
    assert_eq!(
        client.grid_calls.load(Ordering::SeqCst),
        0,
        "live polling must never fetch /grid"
    );
    assert_eq!(
        client.riders_calls.load(Ordering::SeqCst),
        0,
        "live polling must never fetch /riders"
    );
    assert_eq!(
        client.teams_calls.load(Ordering::SeqCst),
        0,
        "live polling must never fetch /teams"
    );
    assert!(
        client.sessions_calls.load(Ordering::SeqCst) <= 1,
        "weather enrichment must be cached across 3s live ticks"
    );
}

#[tokio::test]
async fn service_with_policy_allows_one_shot_force_refresh_without_mutating_base_service() {
    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let client = FakeMotoGpClient::default();
    let normal_service = MotoGpService::new(client.clone(), cache, CachePolicy::Normal);

    let _ = normal_service.seasons().await.expect("initial fetch");
    assert_eq!(client.seasons_calls.load(Ordering::SeqCst), 1);

    // Normal policy serves from disk cache
    let _ = normal_service.seasons().await.expect("cached fetch");
    assert_eq!(client.seasons_calls.load(Ordering::SeqCst), 1);

    // One-shot ForceRefresh bypasses disk cache
    let forced = normal_service.with_policy(CachePolicy::ForceRefresh);
    assert_eq!(forced.policy(), CachePolicy::ForceRefresh);
    assert_eq!(normal_service.policy(), CachePolicy::Normal);
    let _ = forced.seasons().await.expect("forced refresh");
    assert_eq!(client.seasons_calls.load(Ordering::SeqCst), 2);

    // Base service still serves from cache afterwards
    let _ = normal_service.seasons().await.expect("still normal");
    assert_eq!(client.seasons_calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn teams_handles_motoe_category_without_category_not_found_error() {
    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let service = MotoGpService::new(FakeMotoGpClient::default(), cache, CachePolicy::Normal);

    // MotoE™ (legacy_id: 19) resolves directly to its verified Broadcast `/teams` UUID.
    let (year, cat_name, teams) = service
        .teams(Some(SeasonYear::new(2025)), Some("MotoE™"))
        .await
        .expect("MotoE teams must not fail with CategoryNotFound");
    assert_eq!(year, SeasonYear::new(2025));
    assert_eq!(cat_name, "MotoE™");
    assert!(!teams.is_empty());
}

#[tokio::test]
async fn riders_and_teams_query_verified_broadcast_uuids_for_all_modern_classes() {
    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let client = FakeMotoGpClient::default();
    let service = MotoGpService::new(client.clone(), cache, CachePolicy::Normal);

    let (_, moto3_riders) = service
        .riders(Some(SeasonYear::new(2025)), Some("Moto3™"))
        .await
        .expect("Moto3 riders must succeed");
    assert!(!moto3_riders.is_empty());
    let _ = service
        .teams(Some(SeasonYear::new(2025)), Some("Moto3™"))
        .await
        .expect("Moto3 teams must succeed");
    let _ = service
        .riders(Some(SeasonYear::new(2025)), Some("MotoE™"))
        .await
        .expect("MotoE riders must succeed");
    let _ = service
        .teams(Some(SeasonYear::new(2025)), Some("Moto2™"))
        .await
        .expect("Moto2 teams must succeed");
    let _ = service
        .teams(Some(SeasonYear::new(2025)), Some("MotoGP™"))
        .await
        .expect("MotoGP teams must succeed");

    let queried = client.teams_category_uuids.lock().expect("lock").clone();
    assert_eq!(
        queried,
        vec![
            "1ab203aa-e292-4842-8bed-971911357af1".to_owned(), // Moto3
            "cf196668-f900-4116-af79-810b91828a37".to_owned(), // MotoE
            "ea854a67-73a4-4a28-ac77-d67b3b2a530a".to_owned(), // Moto2
            "737ab122-76e1-4081-bedb-334caaa18c70".to_owned(), // MotoGP
        ]
    );
    // Moto3 teams call reuses the exact cached Moto3 `/teams` response from `riders()`
    assert_eq!(client.teams_calls.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn historical_classes_resolve_distinct_broadcast_uuids_and_skip_unsupported_classes() {
    let temp = TempDir::new().expect("tempdir");
    let cache = DiskCache::with_root(temp.path().join("cache"));
    let client = FakeMotoGpClient {
        custom_categories: Some(vec![
            ResultsCategoryDto {
                id: CategoryUuid::new("e8c110ad-64aa-4e8e-8a86-f2f152f6a942"),
                name: "500cc".to_owned(),
                legacy_id: Some(3), // Live Results API shares legacy_id 3 with MotoGP
            },
            ResultsCategoryDto {
                id: CategoryUuid::new("008a50a7-e302-44ba-b468-7e9999324c64"),
                name: "250cc".to_owned(),
                legacy_id: Some(5),
            },
            ResultsCategoryDto {
                id: CategoryUuid::new("2391edcb-13be-4389-8627-5a5c3f967e85"),
                name: "125cc".to_owned(),
                legacy_id: Some(10),
            },
            ResultsCategoryDto {
                id: CategoryUuid::new("00000000-0000-0000-0000-000000000350"),
                name: "350cc".to_owned(),
                legacy_id: Some(99),
            },
        ]),
        ..FakeMotoGpClient::default()
    };
    let service = MotoGpService::new(client.clone(), cache, CachePolicy::Normal);

    let _ = service
        .riders(Some(SeasonYear::new(2012)), Some("500cc"))
        .await
        .expect("500cc riders");
    let _ = service
        .riders(Some(SeasonYear::new(2012)), Some("250cc"))
        .await
        .expect("250cc riders");
    let _ = service
        .riders(Some(SeasonYear::new(2012)), Some("125cc"))
        .await
        .expect("125cc riders");
    let (_, vintage_riders) = service
        .riders(Some(SeasonYear::new(2012)), Some("350cc"))
        .await
        .expect("350cc riders returns cleanly without error");
    assert!(vintage_riders.is_empty());
    // Must not fall back to current-grid `/riders` on a historical season!
    assert_eq!(client.riders_calls.load(Ordering::SeqCst), 0);

    let queried = client.teams_category_uuids.lock().expect("lock").clone();
    assert_eq!(
        queried,
        vec![
            "5a2a0bae-2060-475e-867d-3b6a34dbe370".to_owned(), // 500cc (NOT MotoGP's 737ab122)
            "f4c00279-2ae2-42fa-8bce-01c5eaedf392".to_owned(), // 250cc
            "578be24b-3cd6-498f-9ed8-f0817be88467".to_owned(), // 125cc
        ]
    );
}
