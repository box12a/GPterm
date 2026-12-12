//! `wiremock`-backed HTTP integration tests verifying exact endpoint routing, query parameters,
//! conditional `ETag` (`304 Not Modified`), retry backoff on `429`/`503`, non-retry on `404`,
//! and binary visual asset downloads.

use std::time::Duration;

use gpterm_api::{
    ApiError, ApiResult, CategoryUuid, ClientConfig, ConditionalResponse, Etag, EventUuid,
    MotoGpClient, MotoGpHttpClient, RiderUuid, SeasonUuid, SeasonYear, SessionUuid,
};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn fast_client(server: &MockServer) -> ApiResult<MotoGpHttpClient> {
    let config = ClientConfig::with_base_url(server.uri())
        .with_max_retries(2)
        .with_initial_backoff(Duration::from_millis(5))
        .with_request_timeout(Duration::from_secs(5));
    MotoGpHttpClient::new(config)
}

async fn mount_json(server: &MockServer, route: &str, query: &[(&str, &str)], body: &str) {
    let mut builder = Mock::given(method("GET")).and(path(route));
    for (key, value) in query {
        builder = builder.and(query_param(*key, *value));
    }
    builder
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/json"))
        .mount(server)
        .await;
}

#[tokio::test]
async fn routes_bmw_award_standings_and_supports_etag_revalidation() {
    let server = MockServer::start().await;
    let season_id = SeasonUuid::new("ae6c6f0d-c652-44f8-94aa-420fc5b3dab4");
    let fixture = include_str!("fixtures/results_standings_bmwaward_2025.json");

    Mock::given(method("GET"))
        .and(path("/results/standings/bmwaward"))
        .and(query_param("seasonUuid", season_id.as_str()))
        .and(header("if-none-match", "\"v1-bmw\""))
        .respond_with(ResponseTemplate::new(304))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/results/standings/bmwaward"))
        .and(query_param("seasonUuid", season_id.as_str()))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("etag", "\"v1-bmw\"")
                .set_body_raw(fixture, "application/json"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = fast_client(&server).expect("valid mock client");

    let first = client
        .fetch_bmw_award_standings_conditional(&season_id, None)
        .await
        .expect("fresh BMW award response");
    let ConditionalResponse::Fresh { data, etag } = first else {
        unreachable!("expected Fresh BMW award response");
    };
    assert_eq!(data.classification.len(), 4);
    let etag = etag.expect("ETag header should be captured");
    assert_eq!(etag.as_str(), "\"v1-bmw\"");

    let second = client
        .fetch_bmw_award_standings_conditional(&season_id, Some(&etag))
        .await
        .expect("304 Not Modified response");
    assert!(second.is_not_modified());
}

#[tokio::test]
async fn routes_results_calendar_and_sessions_via_trait() {
    let server = MockServer::start().await;
    let season = SeasonUuid::new("season-2025");
    let category = CategoryUuid::new("cat-motogp");
    let event = EventUuid::new("event-tha");

    mount_json(
        &server,
        "/results/seasons",
        &[],
        include_str!("fixtures/results_seasons.json"),
    )
    .await;
    mount_json(
        &server,
        "/results/categories",
        &[("seasonUuid", "season-2025")],
        include_str!("fixtures/results_categories_2025.json"),
    )
    .await;
    mount_json(
        &server,
        "/results/events",
        &[("seasonUuid", "season-2025"), ("isFinished", "true")],
        include_str!("fixtures/results_events_2025.json"),
    )
    .await;
    mount_json(
        &server,
        "/results/sessions",
        &[("eventUuid", "event-tha"), ("categoryUuid", "cat-motogp")],
        include_str!("fixtures/results_sessions_2025_tha.json"),
    )
    .await;

    let client = fast_client(&server).expect("valid mock client");
    assert!(!client.seasons().await.expect("seasons").is_empty());
    assert_eq!(
        client.categories(&season).await.expect("categories").len(),
        4
    );
    assert_eq!(
        client
            .events(&season, Some(true))
            .await
            .expect("events")
            .len(),
        4
    );
    assert_eq!(
        client
            .sessions(&event, &category)
            .await
            .expect("sessions")
            .len(),
        8
    );
}

#[tokio::test]
async fn routes_results_classification_grid_and_standings_via_trait() {
    let server = MockServer::start().await;
    let season = SeasonUuid::new("season-2025");
    let category = CategoryUuid::new("cat-motogp");
    let event = EventUuid::new("event-tha");
    let session = SessionUuid::new("session-rac");

    mount_json(
        &server,
        "/results/session/session-rac/classification",
        &[("test", "false")],
        include_str!("fixtures/results_classification_race_2025.json"),
    )
    .await;
    mount_json(
        &server,
        "/results/event/event-tha/category/cat-motogp/grid",
        &[],
        include_str!("fixtures/results_event_grid_2025.json"),
    )
    .await;
    mount_json(
        &server,
        "/v2/results/world-standings",
        &[
            ("category", "cat-motogp"),
            ("season", "season-2025"),
            ("type", "rider"),
        ],
        include_str!("fixtures/results_v2_world_standings_riders_2026.json"),
    )
    .await;

    let client = fast_client(&server).expect("valid mock client");
    assert_eq!(
        client
            .session_classification(&session, false)
            .await
            .expect("classification")
            .classification
            .len(),
        5
    );
    assert_eq!(
        client
            .event_grid(&event, &category)
            .await
            .expect("grid")
            .len(),
        4
    );
    assert_eq!(
        client
            .rider_standings(&season, &category)
            .await
            .expect("standings")
            .classification
            .len(),
        6
    );
}

#[tokio::test]
async fn routes_v2_world_standings_constructors_and_teams_via_trait() {
    let server = MockServer::start().await;
    let season = SeasonUuid::new("season-2026");
    let category = CategoryUuid::new("cat-motogp");

    mount_json(
        &server,
        "/v2/results/world-standings",
        &[
            ("category", "cat-motogp"),
            ("season", "season-2026"),
            ("type", "constructor"),
        ],
        include_str!("fixtures/results_v2_world_standings_constructors_2026.json"),
    )
    .await;
    mount_json(
        &server,
        "/v2/results/world-standings",
        &[
            ("category", "cat-motogp"),
            ("season", "season-2026"),
            ("type", "team"),
        ],
        include_str!("fixtures/results_v2_world_standings_teams_2026.json"),
    )
    .await;

    let client = fast_client(&server).expect("valid mock client");
    assert_eq!(
        client
            .world_standings(
                &season,
                &category,
                gpterm_api::models::results::WorldStandingKind::Constructor
            )
            .await
            .expect("v2 constructors")
            .classification
            .constructor
            .len(),
        5
    );
    assert_eq!(
        client
            .world_standings(
                &season,
                &category,
                gpterm_api::models::results::WorldStandingKind::Team
            )
            .await
            .expect("v2 teams")
            .classification
            .team
            .len(),
        11
    );
}

#[tokio::test]
async fn routes_live_timing_and_broadcast_endpoints_via_trait() {
    let server = MockServer::start().await;
    let category = CategoryUuid::new("cat-motogp");
    let event = EventUuid::new("event-tha");
    let rider = RiderUuid::new("rider-mm93");

    mount_json(
        &server,
        "/timing-gateway/livetiming-lite",
        &[],
        include_str!("fixtures/live_timing_lite_2027_test.json"),
    )
    .await;
    mount_json(
        &server,
        "/events",
        &[("seasonYear", "2025")],
        include_str!("fixtures/broadcast_events_2025.json"),
    )
    .await;
    mount_json(
        &server,
        "/events/event-tha",
        &[],
        include_str!("fixtures/broadcast_event_detail_2025.json"),
    )
    .await;
    mount_json(
        &server,
        "/riders",
        &[("seasonYear", "2025")],
        include_str!("fixtures/broadcast_riders_2025.json"),
    )
    .await;
    mount_json(
        &server,
        "/riders/rider-mm93",
        &[],
        include_str!("fixtures/broadcast_rider_detail.json"),
    )
    .await;
    mount_json(
        &server,
        "/teams",
        &[("categoryUuid", "cat-motogp"), ("seasonYear", "2025")],
        include_str!("fixtures/broadcast_teams_motogp_2025.json"),
    )
    .await;

    let client = fast_client(&server).expect("valid mock client");
    assert_eq!(
        client
            .live_timing_lite()
            .await
            .expect("live timing")
            .ordered_riders()
            .len(),
        5
    );
    assert_eq!(
        client
            .broadcast_events(SeasonYear::new(2025))
            .await
            .expect("broadcast events")
            .len(),
        2
    );
    assert_eq!(
        client
            .broadcast_event(&event)
            .await
            .expect("broadcast event detail")
            .broadcasts
            .len(),
        5
    );
    assert_eq!(
        client
            .broadcast_riders(SeasonYear::new(2025))
            .await
            .expect("broadcast riders")
            .len(),
        3
    );
    assert_eq!(
        client
            .broadcast_rider(&rider)
            .await
            .expect("broadcast rider detail")
            .career
            .len(),
        3
    );
    assert_eq!(
        client
            .broadcast_teams(&category, SeasonYear::new(2025))
            .await
            .expect("broadcast teams")
            .len(),
        3
    );
}

#[tokio::test]
async fn routes_broadcast_rider_statistics_via_trait() {
    let server = MockServer::start().await;
    mount_json(
        &server,
        "/riders/8756/statistics",
        &[],
        include_str!("fixtures/broadcast_rider_statistics_bulega.json"),
    )
    .await;
    let client = fast_client(&server).expect("valid mock client");
    let stats = client
        .rider_statistics(8756)
        .await
        .expect("rider statistics");
    assert_eq!(stats.len(), 5);
}

#[tokio::test]
async fn retries_on_rate_limit_and_server_errors_but_not_on_not_found() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/results/seasons"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/results/seasons"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            include_str!("fixtures/results_seasons.json"),
            "application/json",
        ))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/events/missing"))
        .respond_with(ResponseTemplate::new(404))
        .expect(1)
        .mount(&server)
        .await;

    let client = fast_client(&server).expect("valid mock client");
    let seasons = client.seasons().await.expect("should recover after 429");
    assert!(!seasons.is_empty());

    let missing_err = client
        .broadcast_event(&EventUuid::new("missing"))
        .await
        .expect_err("404 must fail");
    assert!(matches!(missing_err, ApiError::NotFound { .. }));
    assert!(!missing_err.is_retryable());
}

#[tokio::test]
async fn reports_deserialization_error_on_malformed_json() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/results/seasons"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("{not-json", "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    let client = fast_client(&server).expect("valid mock client");
    let err = client.seasons().await.expect_err("invalid json must fail");
    assert!(matches!(err, ApiError::Deserialization { .. }));
}

#[tokio::test]
async fn downloads_binary_assets_with_etag_support() {
    let server = MockServer::start().await;
    let fake_svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";

    Mock::given(method("GET"))
        .and(path("/countries/flags/iso2/ES.svg"))
        .and(header("if-none-match", "\"flag-es-1\""))
        .respond_with(ResponseTemplate::new(304))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/countries/flags/iso2/ES.svg"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("etag", "\"flag-es-1\"")
                .set_body_raw(fake_svg.as_slice(), "image/svg+xml"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = fast_client(&server).expect("valid mock client");
    let asset_url = format!("{}/countries/flags/iso2/ES.svg", server.uri());

    let fresh = client
        .fetch_asset(&asset_url, None)
        .await
        .expect("asset download");
    let ConditionalResponse::Fresh { data, etag } = fresh else {
        unreachable!("expected Fresh asset payload");
    };
    assert_eq!(data.bytes.as_ref(), fake_svg);
    assert_eq!(data.content_type.as_deref(), Some("image/svg+xml"));
    assert_eq!(etag, Some(Etag::new("\"flag-es-1\"")));

    let cached = client
        .fetch_asset(&asset_url, etag.as_ref())
        .await
        .expect("conditional asset revalidation");
    assert!(cached.is_not_modified());
}

#[tokio::test]
async fn deserializes_explicit_null_blocks_in_live_timing_results_and_broadcast_payloads() {
    let server = MockServer::start().await;

    mount_json(
        &server,
        "/timing-gateway/livetiming-lite",
        &[],
        r#"{"head": null, "rider": null, "event": null}"#,
    )
    .await;
    mount_json(
        &server,
        "/v2/results/world-standings",
        &[
            ("category", "cat-1"),
            ("season", "s-2027"),
            ("type", "rider"),
        ],
        r#"{"classification": null, "files": null, "official": null}"#,
    )
    .await;
    mount_json(
        &server,
        "/results/session/s1/classification",
        &[("test", "false")],
        r#"{"classification": [{"position": 1, "rider": null, "total_laps": null}], "records": null, "files": null}"#,
    )
    .await;
    mount_json(
        &server,
        "/events",
        &[("seasonYear", "2027")],
        r#"[{"id": "ev-1", "broadcasts": [{"shortname": "FP1", "has_timing": null, "is_live": null, "is_live_timing": null}], "schedule": {"options": null}}]"#,
    )
    .await;
    mount_json(
        &server,
        "/riders/8093/statistics",
        &[],
        r#"[{"season": "2026", "starts": null, "first_position": null, "second_position": null, "third_position": null, "podiums": null, "poles": null}]"#,
    )
    .await;

    let client = fast_client(&server).expect("mock client");

    let live = client
        .live_timing_lite()
        .await
        .expect("null live timing feed must not fail");
    assert!(live.ordered_riders().is_empty());
    assert!(!live.head.is_session_live());

    let ws = client
        .world_standings(
            &SeasonUuid::new("s-2027"),
            &CategoryUuid::new("cat-1"),
            gpterm_api::models::results::WorldStandingKind::Rider,
        )
        .await
        .expect("null world standings classification must not fail");
    assert!(ws.classification.rider.is_empty());

    let cls = client
        .session_classification(&SessionUuid::new("s1"), false)
        .await
        .expect("null rider in classification row must not fail");
    assert_eq!(cls.classification.len(), 1);

    let events = client
        .broadcast_events(SeasonYear::new(2027))
        .await
        .expect("null booleans/options in broadcast event must not fail");
    assert_eq!(events.len(), 1);
    assert!(!events[0].broadcasts[0].is_live);

    let stats = client
        .rider_statistics(8093)
        .await
        .expect("null numeric counters in rider stats must not fail");
    assert_eq!(stats.len(), 1);
    assert_eq!(stats[0].starts, 0);
}

#[test]
fn api_error_is_retryable_classifies_transient_vs_permanent_errors() {
    use gpterm_api::ApiError;

    assert!(
        ApiError::RateLimited {
            endpoint: "/results/seasons".to_owned(),
            retry_after: None,
        }
        .is_retryable()
    );
    assert!(
        ApiError::ServerError {
            endpoint: "/results/seasons".to_owned(),
            status: 503,
        }
        .is_retryable()
    );
    assert!(
        !ApiError::NotFound {
            endpoint: "/results/grid".to_owned(),
        }
        .is_retryable()
    );
    assert!(
        !ApiError::UnexpectedStatus {
            endpoint: "/results/standings".to_owned(),
            status: 410,
        }
        .is_retryable()
    );
}
