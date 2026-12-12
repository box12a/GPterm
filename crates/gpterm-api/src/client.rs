//! Resilient async HTTP client (`reqwest` + `rustls`) and mockable [`MotoGpClient`] trait.

use std::future::Future;
use std::time::Duration;

use reqwest::header::{ACCEPT, CONTENT_TYPE, ETAG, IF_NONE_MATCH, RETRY_AFTER, USER_AGENT};
use reqwest::{Client, StatusCode};
use serde::de::DeserializeOwned;
use tracing::{debug, warn};
use url::Url;

use crate::DEFAULT_BASE_URL;
use crate::error::{ApiError, ApiResult};
use crate::models::broadcast::{
    BroadcastEventDto, BroadcastRiderDto, BroadcastTeamDto, RiderSeasonStatDto,
};
use crate::models::live_timing::LiveTimingFeedDto;
use crate::models::results::{
    BmwAwardResponseDto, GridPositionDto, ResultsCategoryDto, ResultsEventDto, ResultsSessionDto,
    SeasonDto, SessionClassificationResponseDto, StandingsResponseDto, WorldStandingKind,
    WorldStandingsResponseDto,
};
use crate::types::{
    AssetPayload, CategoryUuid, ConditionalResponse, Etag, EventUuid, RiderUuid, SeasonUuid,
    SeasonYear, SessionUuid,
};

/// Default HTTP `User-Agent` sent to MotoGP Pulselive endpoints.
pub const DEFAULT_USER_AGENT: &str = concat!("GPterm/", env!("CARGO_PKG_VERSION"));

/// Configuration for [`MotoGpHttpClient`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    /// Base URL of the MotoGP Pulselive API (trailing slash optional).
    pub base_url: String,
    /// `User-Agent` header value.
    pub user_agent: String,
    /// TCP/TLS connection timeout.
    pub connect_timeout: Duration,
    /// Total per-request timeout.
    pub request_timeout: Duration,
    /// Maximum retry attempts after an initial transient failure (`429`, `5xx`, transport).
    pub max_retries: u32,
    /// Base delay for exponential backoff between retries.
    pub initial_backoff: Duration,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_owned(),
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(20),
            max_retries: 3,
            initial_backoff: Duration::from_millis(300),
        }
    }
}

impl ClientConfig {
    /// Creates a new configuration targeting a custom base URL (useful for tests or mirrors).
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            ..Self::default()
        }
    }

    /// Overrides the maximum retry count on transient HTTP errors.
    #[must_use]
    pub const fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Overrides the base exponential backoff duration.
    #[must_use]
    pub const fn with_initial_backoff(mut self, initial_backoff: Duration) -> Self {
        self.initial_backoff = initial_backoff;
        self
    }

    /// Overrides the per-request timeout.
    #[must_use]
    pub const fn with_request_timeout(mut self, request_timeout: Duration) -> Self {
        self.request_timeout = request_timeout;
        self
    }
}

/// Async abstraction over the MotoGP Pulselive API so `gpterm-core` can be tested with in-memory mocks.
pub trait MotoGpClient: Send + Sync {
    /// Fetches all available championship seasons (`GET /results/seasons`).
    fn seasons(&self) -> impl Future<Output = ApiResult<Vec<SeasonDto>>> + Send;

    /// Fetches all championship categories for a season (`GET /results/categories`).
    fn categories(
        &self,
        season_uuid: &SeasonUuid,
    ) -> impl Future<Output = ApiResult<Vec<ResultsCategoryDto>>> + Send;

    /// Fetches all events (Grands Prix and tests) for a season (`GET /results/events`).
    fn events(
        &self,
        season_uuid: &SeasonUuid,
        is_finished: Option<bool>,
    ) -> impl Future<Output = ApiResult<Vec<ResultsEventDto>>> + Send;

    /// Fetches all track sessions for an event and category (`GET /results/sessions`).
    fn sessions(
        &self,
        event_uuid: &EventUuid,
        category_uuid: &CategoryUuid,
    ) -> impl Future<Output = ApiResult<Vec<ResultsSessionDto>>> + Send;

    /// Fetches the classification and records for a session (`GET /results/session/{id}/classification`).
    fn session_classification(
        &self,
        session_uuid: &SessionUuid,
        is_test: bool,
    ) -> impl Future<Output = ApiResult<SessionClassificationResponseDto>> + Send;

    /// Fetches the starting grid for an event and category (`GET /results/event/{event}/category/{cat}/grid`).
    fn event_grid(
        &self,
        event_uuid: &EventUuid,
        category_uuid: &CategoryUuid,
    ) -> impl Future<Output = ApiResult<Vec<GridPositionDto>>> + Send;

    /// Fetches championship rider standings (backed by `v2/results/world-standings?type=rider`).
    fn rider_standings(
        &self,
        season_uuid: &SeasonUuid,
        category_uuid: &CategoryUuid,
    ) -> impl Future<Output = ApiResult<StandingsResponseDto>> + Send;

    /// Fetches official MotoGP `v2` World Standings (`GET /motogp/v2/results/world-standings`)
    /// for Riders, Constructors, or Teams.
    fn world_standings(
        &self,
        season_uuid: &SeasonUuid,
        category_uuid: &CategoryUuid,
        kind: WorldStandingKind,
    ) -> impl Future<Output = ApiResult<WorldStandingsResponseDto>> + Send;

    /// Fetches BMW M Award qualifying standings (`GET /results/standings/bmwaward`).
    fn bmw_award_standings(
        &self,
        season_uuid: &SeasonUuid,
    ) -> impl Future<Output = ApiResult<BmwAwardResponseDto>> + Send;

    /// Fetches the live timing snapshot (`GET /timing-gateway/livetiming-lite`).
    fn live_timing_lite(&self) -> impl Future<Output = ApiResult<LiveTimingFeedDto>> + Send;

    /// Fetches Broadcast-enriched events for a season year (`GET /events?seasonYear=...`).
    fn broadcast_events(
        &self,
        season_year: SeasonYear,
    ) -> impl Future<Output = ApiResult<Vec<BroadcastEventDto>>> + Send;

    /// Fetches a single Broadcast-enriched event detail (`GET /events/{eventUuid}`).
    fn broadcast_event(
        &self,
        event_uuid: &EventUuid,
    ) -> impl Future<Output = ApiResult<BroadcastEventDto>> + Send;

    /// Fetches Broadcast rider profiles for a season year (`GET /riders?seasonYear=...`).
    fn broadcast_riders(
        &self,
        season_year: SeasonYear,
    ) -> impl Future<Output = ApiResult<Vec<BroadcastRiderDto>>> + Send;

    /// Fetches a single Broadcast rider detail (`GET /riders/{riderUuid}`).
    fn broadcast_rider(
        &self,
        rider_uuid: &RiderUuid,
    ) -> impl Future<Output = ApiResult<BroadcastRiderDto>> + Send;

    /// Fetches season-by-season career championship statistics across all categories
    /// (`GET /riders/{legacyId}/statistics`).
    fn rider_statistics(
        &self,
        legacy_id: u64,
    ) -> impl Future<Output = ApiResult<Vec<RiderSeasonStatDto>>> + Send;

    /// Fetches Broadcast teams with official hex colors (`GET /teams?categoryUuid=...&seasonYear=...`).
    fn broadcast_teams(
        &self,
        category_uuid: &CategoryUuid,
        season_year: SeasonYear,
    ) -> impl Future<Output = ApiResult<Vec<BroadcastTeamDto>>> + Send;

    /// Downloads an official binary visual asset (flag, circuit SVG/PNG, portrait) with optional `ETag`.
    fn fetch_asset(
        &self,
        asset_url: &str,
        if_none_match: Option<&Etag>,
    ) -> impl Future<Output = ApiResult<ConditionalResponse<AssetPayload>>> + Send;
}

/// Production HTTP client for the MotoGP Pulselive API built on `reqwest` (`rustls`).
#[derive(Debug, Clone)]
pub struct MotoGpHttpClient {
    http: Client,
    base_url: Url,
    config: ClientConfig,
}

impl MotoGpHttpClient {
    /// Creates a new client with default production settings (`https://api.motogp.pulselive.com/motogp/v1`).
    pub fn with_defaults() -> ApiResult<Self> {
        Self::new(ClientConfig::default())
    }

    /// Creates a new client using the supplied [`ClientConfig`].
    pub fn new(config: ClientConfig) -> ApiResult<Self> {
        let normalized_base = format!("{}/", config.base_url.trim_end_matches('/'));
        let base_url = Url::parse(&normalized_base).map_err(|source| ApiError::InvalidUrl {
            url: config.base_url.clone(),
            source,
        })?;

        let http = Client::builder()
            .connect_timeout(config.connect_timeout)
            .timeout(config.request_timeout)
            .user_agent(&config.user_agent)
            .build()
            .map_err(ApiError::ClientBuild)?;

        Ok(Self {
            http,
            base_url,
            config,
        })
    }

    /// Returns the parsed base URL configured on this client.
    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// Builds an endpoint URL under `base_url` with optional query parameters.
    pub(crate) fn build_url(&self, path: &str, query: &[(&str, String)]) -> ApiResult<Url> {
        let relative = path.trim_start_matches('/');
        let mut url = self
            .base_url
            .join(relative)
            .map_err(|source| ApiError::InvalidUrl {
                url: path.to_owned(),
                source,
            })?;

        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
        }
        Ok(url)
    }

    /// Builds a MotoGP Pulselive `v2` endpoint URL from `base_url`.
    ///
    /// Replaces a trailing `/v1/` segment with `/v2/` on production URLs
    /// (`https://api.motogp.pulselive.com/motogp/v1/` → `.../motogp/v2/<path>`),
    /// or joins `v2/<path>` on custom test/mirror base URLs (e.g., `wiremock`).
    pub(crate) fn build_v2_url(&self, path: &str, query: &[(&str, String)]) -> ApiResult<Url> {
        let relative = path.trim_start_matches('/');
        let mut v2_base = self.base_url.clone();
        if let Some(prefix) = v2_base.path().strip_suffix("/v1/") {
            let new_path = format!("{prefix}/v2/");
            v2_base.set_path(&new_path);
            let mut url = v2_base
                .join(relative)
                .map_err(|source| ApiError::InvalidUrl {
                    url: path.to_owned(),
                    source,
                })?;
            if !query.is_empty() {
                let mut pairs = url.query_pairs_mut();
                for (key, value) in query {
                    pairs.append_pair(key, value);
                }
            }
            Ok(url)
        } else {
            self.build_url(&format!("v2/{relative}"), query)
        }
    }

    /// Sends a `GET` request against a MotoGP Pulselive `v2` endpoint expecting JSON.
    pub(crate) async fn get_v2_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> ApiResult<T> {
        let url = self.build_v2_url(path, query)?;
        let endpoint = url.path().to_owned();

        let response = self.send_with_retry(&url, &endpoint, true, None).await?;
        let Some((bytes, _etag, _content_type)) = response else {
            return Err(ApiError::UnexpectedStatus {
                endpoint,
                status: StatusCode::NOT_MODIFIED.as_u16(),
            });
        };

        serde_json::from_slice::<T>(&bytes)
            .map_err(|source| ApiError::Deserialization { endpoint, source })
    }

    /// Sends a conditional `GET` request expecting JSON, honoring `ETag` / `If-None-Match` and retry backoff.
    pub(crate) async fn get_json_conditional<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        if_none_match: Option<&Etag>,
    ) -> ApiResult<ConditionalResponse<T>> {
        let url = self.build_url(path, query)?;
        let endpoint = url.path().to_owned();

        let response = self
            .send_with_retry(&url, &endpoint, true, if_none_match)
            .await?;

        let Some((bytes, etag, _content_type)) = response else {
            return Ok(ConditionalResponse::NotModified);
        };

        let data = serde_json::from_slice::<T>(&bytes)
            .map_err(|source| ApiError::Deserialization { endpoint, source })?;

        Ok(ConditionalResponse::Fresh { data, etag })
    }

    /// Sends a `GET` request expecting a fresh JSON payload (no `If-None-Match` header).
    pub(crate) async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> ApiResult<T> {
        match self.get_json_conditional(path, query, None).await? {
            ConditionalResponse::Fresh { data, .. } => Ok(data),
            ConditionalResponse::NotModified => Err(ApiError::UnexpectedStatus {
                endpoint: path.to_owned(),
                status: StatusCode::NOT_MODIFIED.as_u16(),
            }),
        }
    }

    /// Downloads raw binary bytes from an arbitrary absolute asset URL with retry & `ETag` support.
    pub(crate) async fn get_bytes_conditional(
        &self,
        raw_url: &str,
        if_none_match: Option<&Etag>,
    ) -> ApiResult<ConditionalResponse<AssetPayload>> {
        let url = Url::parse(raw_url).map_err(|source| ApiError::InvalidUrl {
            url: raw_url.to_owned(),
            source,
        })?;
        let endpoint = raw_url.to_owned();

        let response = self
            .send_with_retry(&url, &endpoint, false, if_none_match)
            .await?;

        let Some((bytes, etag, content_type)) = response else {
            return Ok(ConditionalResponse::NotModified);
        };

        Ok(ConditionalResponse::Fresh {
            data: AssetPayload {
                bytes,
                content_type,
            },
            etag,
        })
    }

    async fn send_with_retry(
        &self,
        url: &Url,
        endpoint: &str,
        expect_json: bool,
        if_none_match: Option<&Etag>,
    ) -> ApiResult<Option<(bytes::Bytes, Option<Etag>, Option<String>)>> {
        let max_attempts = self.config.max_retries.saturating_add(1);

        for attempt in 0..max_attempts {
            let mut request = self
                .http
                .get(url.clone())
                .header(USER_AGENT, &self.config.user_agent);

            if expect_json {
                request = request.header(ACCEPT, "application/json");
            }
            if let Some(etag) = if_none_match {
                request = request.header(IF_NONE_MATCH, etag.as_str());
            }

            let outcome = match request.send().await {
                Ok(resp) => Self::handle_response(resp, endpoint).await,
                Err(source) => Err(ApiError::Transport {
                    endpoint: endpoint.to_owned(),
                    source,
                }),
            };

            match outcome {
                Ok(result) => return Ok(result),
                Err(err) => {
                    let has_more_attempts = attempt + 1 < max_attempts;
                    if !has_more_attempts || !err.is_retryable() {
                        return Err(err);
                    }

                    let delay = self.retry_delay(attempt, &err);
                    warn!(
                        endpoint,
                        attempt = attempt + 1,
                        delay_ms = delay.as_millis(),
                        error = %err,
                        "transient MotoGP API error; backing off before retry"
                    );
                    tokio::time::sleep(delay).await;
                }
            }
        }

        Err(ApiError::ServerError {
            endpoint: endpoint.to_owned(),
            status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
        })
    }

    async fn handle_response(
        response: reqwest::Response,
        endpoint: &str,
    ) -> ApiResult<Option<(bytes::Bytes, Option<Etag>, Option<String>)>> {
        let status = response.status();
        debug!(endpoint, status = status.as_u16(), "received HTTP response");

        if status == StatusCode::NOT_MODIFIED {
            return Ok(None);
        }

        if status.is_success() {
            let etag = response
                .headers()
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .map(Etag::new);
            let content_type = response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);
            let bytes = response
                .bytes()
                .await
                .map_err(|source| ApiError::Transport {
                    endpoint: endpoint.to_owned(),
                    source,
                })?;
            return Ok(Some((bytes, etag, content_type)));
        }

        match status {
            StatusCode::NOT_FOUND => Err(ApiError::NotFound {
                endpoint: endpoint.to_owned(),
            }),
            StatusCode::TOO_MANY_REQUESTS => {
                let retry_after = response
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(Duration::from_secs);
                Err(ApiError::RateLimited {
                    endpoint: endpoint.to_owned(),
                    retry_after,
                })
            }
            s if s.is_server_error() => Err(ApiError::ServerError {
                endpoint: endpoint.to_owned(),
                status: s.as_u16(),
            }),
            other => Err(ApiError::UnexpectedStatus {
                endpoint: endpoint.to_owned(),
                status: other.as_u16(),
            }),
        }
    }

    fn retry_delay(&self, attempt: u32, err: &ApiError) -> Duration {
        if let ApiError::RateLimited {
            retry_after: Some(server_delay),
            ..
        } = err
        {
            return (*server_delay).min(Duration::from_secs(30));
        }
        let factor = 1_u32.checked_shl(attempt.min(6)).unwrap_or(64);
        let computed = self.config.initial_backoff.saturating_mul(factor);
        computed.min(Duration::from_secs(15))
    }
}

impl MotoGpClient for MotoGpHttpClient {
    async fn seasons(&self) -> ApiResult<Vec<SeasonDto>> {
        self.fetch_seasons().await
    }

    async fn categories(&self, season_uuid: &SeasonUuid) -> ApiResult<Vec<ResultsCategoryDto>> {
        self.fetch_categories(season_uuid).await
    }

    async fn events(
        &self,
        season_uuid: &SeasonUuid,
        is_finished: Option<bool>,
    ) -> ApiResult<Vec<ResultsEventDto>> {
        self.fetch_events(season_uuid, is_finished).await
    }

    async fn sessions(
        &self,
        event_uuid: &EventUuid,
        category_uuid: &CategoryUuid,
    ) -> ApiResult<Vec<ResultsSessionDto>> {
        self.fetch_sessions(event_uuid, category_uuid).await
    }

    async fn session_classification(
        &self,
        session_uuid: &SessionUuid,
        is_test: bool,
    ) -> ApiResult<SessionClassificationResponseDto> {
        self.fetch_session_classification(session_uuid, is_test)
            .await
    }

    async fn event_grid(
        &self,
        event_uuid: &EventUuid,
        category_uuid: &CategoryUuid,
    ) -> ApiResult<Vec<GridPositionDto>> {
        self.fetch_event_grid(event_uuid, category_uuid).await
    }

    async fn rider_standings(
        &self,
        season_uuid: &SeasonUuid,
        category_uuid: &CategoryUuid,
    ) -> ApiResult<StandingsResponseDto> {
        self.fetch_rider_standings(season_uuid, category_uuid).await
    }

    async fn world_standings(
        &self,
        season_uuid: &SeasonUuid,
        category_uuid: &CategoryUuid,
        kind: WorldStandingKind,
    ) -> ApiResult<WorldStandingsResponseDto> {
        self.fetch_world_standings(season_uuid, category_uuid, kind)
            .await
    }

    async fn bmw_award_standings(
        &self,
        season_uuid: &SeasonUuid,
    ) -> ApiResult<BmwAwardResponseDto> {
        self.fetch_bmw_award_standings(season_uuid).await
    }

    async fn live_timing_lite(&self) -> ApiResult<LiveTimingFeedDto> {
        self.fetch_live_timing_lite().await
    }

    async fn broadcast_events(&self, season_year: SeasonYear) -> ApiResult<Vec<BroadcastEventDto>> {
        self.fetch_broadcast_events(season_year).await
    }

    async fn broadcast_event(&self, event_uuid: &EventUuid) -> ApiResult<BroadcastEventDto> {
        self.fetch_broadcast_event(event_uuid).await
    }

    async fn broadcast_riders(&self, season_year: SeasonYear) -> ApiResult<Vec<BroadcastRiderDto>> {
        self.fetch_broadcast_riders(season_year).await
    }

    async fn broadcast_rider(&self, rider_uuid: &RiderUuid) -> ApiResult<BroadcastRiderDto> {
        self.fetch_broadcast_rider(rider_uuid).await
    }

    async fn rider_statistics(&self, legacy_id: u64) -> ApiResult<Vec<RiderSeasonStatDto>> {
        self.fetch_rider_statistics(legacy_id).await
    }

    async fn broadcast_teams(
        &self,
        category_uuid: &CategoryUuid,
        season_year: SeasonYear,
    ) -> ApiResult<Vec<BroadcastTeamDto>> {
        self.fetch_broadcast_teams(category_uuid, season_year).await
    }

    async fn fetch_asset(
        &self,
        asset_url: &str,
        if_none_match: Option<&Etag>,
    ) -> ApiResult<ConditionalResponse<AssetPayload>> {
        self.download_asset(asset_url, if_none_match).await
    }
}
