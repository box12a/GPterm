//! High-level MotoGP orchestration service bridging `gpterm-api`, disk caching,
//! Results <-> Broadcast cross-referencing, official color enrichment, and multi-era GP formats.

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};

use gpterm_api::models::broadcast::{
    BroadcastEventDto, BroadcastRiderDto, BroadcastTeamDto, EventBroadcastSlotDto,
};
use gpterm_api::models::results::{
    BmwAwardResponseDto, GridPositionDto, ResultsEventDto, ResultsSessionDto,
    SessionClassificationResponseDto, SessionConditionDto, WorldStandingKind,
    WorldStandingsResponseDto,
};
use gpterm_api::{ApiError, CategoryUuid, ConditionalResponse, MotoGpClient, SeasonYear};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tracing::debug;

use crate::assets::{OfficialColorPair, flag_emoji_from_iso};
use crate::cache::{
    ASSET_TTL, AssetCacheLookup, CURRENT_SEASON_TTL, CachePolicy, CachedAsset, DiskCache,
    HISTORICAL_TTL, METADATA_TTL,
};
use crate::domain::{
    BmwAwardRow, BmwAwardStandings, Category, ChampionshipHistoryEntry, CircuitSpecs,
    ClassificationRow, EventDetail, EventSummary, GridEntry, GroupStandingRow, GroupStandings,
    LiveRiderRow, LiveTimingSnapshot, RiderProfile, RiderStandingRow, RiderStandings, Season,
    SessionClassification, SessionSummary, SpeedKind, TeamProfile, TrackWeather, UpcomingSchedule,
    WeekendFormat, normalize_classification_status, parse_iso_fixed_offset,
};
use crate::error::{CoreError, CoreResult};
use crate::trace::{RequestSource, RequestTrace, RequestTracer};

/// Verified Broadcast API `/teams` category UUIDs keyed by category name and numeric `legacy_id`.
///
/// **Pulselive quirk**: Broadcast `/teams` uses its own category UUID namespace distinct from both
/// Results API (`/results/categories`) and Broadcast `/events` (`categories[].id`). Furthermore,
/// `500cc` shares Results API `legacy_id = 3` with `MotoGP™` (while emitting `legacy_id = -1` on
/// Broadcast rider career steps), so `"500cc"` is matched by normalized name before `legacy_id`.
fn broadcast_teams_category_uuid(category: &Category) -> Option<CategoryUuid> {
    match normalize_category_slug(&category.name).as_str() {
        "500cc" => return Some(CategoryUuid::new("5a2a0bae-2060-475e-867d-3b6a34dbe370")),
        "motogp" => return Some(CategoryUuid::new("737ab122-76e1-4081-bedb-334caaa18c70")),
        "moto2" => return Some(CategoryUuid::new("ea854a67-73a4-4a28-ac77-d67b3b2a530a")),
        "moto3" => return Some(CategoryUuid::new("1ab203aa-e292-4842-8bed-971911357af1")),
        "motoe" => return Some(CategoryUuid::new("cf196668-f900-4116-af79-810b91828a37")),
        "250cc" => return Some(CategoryUuid::new("f4c00279-2ae2-42fa-8bce-01c5eaedf392")),
        "125cc" => return Some(CategoryUuid::new("578be24b-3cd6-498f-9ed8-f0817be88467")),
        _ => {}
    }
    match category.legacy_id {
        Some(3) => Some(CategoryUuid::new("737ab122-76e1-4081-bedb-334caaa18c70")),
        Some(2) => Some(CategoryUuid::new("ea854a67-73a4-4a28-ac77-d67b3b2a530a")),
        Some(1) => Some(CategoryUuid::new("1ab203aa-e292-4842-8bed-971911357af1")),
        Some(19) => Some(CategoryUuid::new("cf196668-f900-4116-af79-810b91828a37")),
        Some(5) => Some(CategoryUuid::new("f4c00279-2ae2-42fa-8bce-01c5eaedf392")),
        Some(10) => Some(CategoryUuid::new("578be24b-3cd6-498f-9ed8-f0817be88467")),
        _ => None,
    }
}

/// Official color lookup table built from Broadcast `/teams` and `/riders`.
#[derive(Debug, Default)]
struct ColorPaletteIndex {
    rider_api_uuids: HashMap<String, OfficialColorPair>,
    team_legacy_ids: HashMap<u32, OfficialColorPair>,
    team_names: HashMap<String, OfficialColorPair>,
    constructor_names: HashMap<String, OfficialColorPair>,
}

impl ColorPaletteIndex {
    fn ingest_teams(&mut self, teams: &[BroadcastTeamDto]) {
        for team in teams {
            let Some(pair) =
                OfficialColorPair::from_api_hex(team.color.as_deref(), team.text_color.as_deref())
            else {
                continue;
            };
            if let Some(legacy_id) = team.legacy_id {
                self.team_legacy_ids.entry(legacy_id).or_insert(pair);
            }
            if let Some(name) = team.name.as_deref() {
                self.team_names
                    .entry(normalize_lookup_key(name))
                    .or_insert(pair);
            }
            if let Some(ctor) = team.constructor.as_ref().and_then(|c| c.name.as_deref()) {
                // Prefer factory/official team color for constructor color
                if team.team_type.as_deref() == Some("Official") {
                    self.constructor_names
                        .insert(normalize_lookup_key(ctor), pair);
                } else {
                    self.constructor_names
                        .entry(normalize_lookup_key(ctor))
                        .or_insert(pair);
                }
            }
            for rider in &team.riders {
                if let Some(id) = rider.id.as_ref() {
                    self.rider_api_uuids
                        .entry(id.as_str().to_owned())
                        .or_insert(pair);
                }
            }
        }
    }

    fn ingest_riders(&mut self, riders: &[BroadcastRiderDto]) {
        for rider in riders {
            let Some(step) = rider.current_career_step.as_ref() else {
                continue;
            };
            let Some(team) = step.team.as_ref() else {
                continue;
            };
            let Some(pair) =
                OfficialColorPair::from_api_hex(team.color.as_deref(), team.text_color.as_deref())
            else {
                continue;
            };
            if let Some(id) = rider.id.as_ref() {
                self.rider_api_uuids
                    .entry(id.as_str().to_owned())
                    .or_insert(pair);
            }
            if let Some(name) = team.name.as_deref() {
                self.team_names
                    .entry(normalize_lookup_key(name))
                    .or_insert(pair);
            }
            if let Some(legacy_id) = team.legacy_id {
                self.team_legacy_ids.entry(legacy_id).or_insert(pair);
            }
        }
    }

    fn lookup_rider_or_team(
        &self,
        rider_api_uuid: Option<&str>,
        team_legacy_id: Option<u32>,
        team_name: Option<&str>,
        constructor_name: Option<&str>,
    ) -> Option<OfficialColorPair> {
        if let Some(uuid) = rider_api_uuid
            && let Some(color) = self.rider_api_uuids.get(uuid)
        {
            return Some(*color);
        }
        if let Some(name) = team_name
            && let Some(color) = self.team_names.get(&normalize_lookup_key(name))
        {
            return Some(*color);
        }
        if let Some(legacy_id) = team_legacy_id
            && let Some(color) = self.team_legacy_ids.get(&legacy_id)
        {
            return Some(*color);
        }
        if let Some(ctor) = constructor_name
            && let Some(color) = self.constructor_names.get(&normalize_lookup_key(ctor))
        {
            return Some(*color);
        }
        None
    }

    fn lookup_constructor(&self, constructor_name: &str) -> Option<OfficialColorPair> {
        self.constructor_names
            .get(&normalize_lookup_key(constructor_name))
            .copied()
    }
}

/// In-memory TTL (60s) for auxiliary live timing enrichments (track weather & broadcast schedule),
/// preventing 3-second live polls from repeatedly reading disk JSON or firing uncached 404s.
const LIVE_ENRICHMENT_TTL: Duration = Duration::from_secs(60);

type LiveWeatherCacheKey = (Option<u16>, String, String, String);

#[derive(Debug, Default)]
struct LiveEnrichmentCache {
    weather: Option<(LiveWeatherCacheKey, Instant, Option<TrackWeather>)>,
    broadcast_events: Option<(u16, Instant, Vec<BroadcastEventDto>)>,
}

/// Core UI-agnostic MotoGP data service combining [`MotoGpClient`], [`DiskCache`], and [`RequestTracer`].
#[derive(Debug, Clone)]
pub struct MotoGpService<C> {
    client: C,
    cache: DiskCache,
    policy: CachePolicy,
    tracer: RequestTracer,
    live_enrichment: Arc<Mutex<LiveEnrichmentCache>>,
}

impl<C: MotoGpClient> MotoGpService<C> {
    /// Creates a new service with the given API client, disk cache, and cache policy.
    pub fn new(client: C, cache: DiskCache, policy: CachePolicy) -> Self {
        Self {
            client,
            cache,
            policy,
            tracer: RequestTracer::new(),
            live_enrichment: Arc::new(Mutex::new(LiveEnrichmentCache::default())),
        }
    }

    /// Returns the active [`CachePolicy`] configured on this service handle.
    #[must_use]
    pub const fn policy(&self) -> CachePolicy {
        self.policy
    }

    /// Returns a lightweight cloned handle sharing the same client, disk cache, tracer,
    /// and in-memory enrichment cache, but applying `policy` for subsequent calls.
    #[must_use]
    pub fn with_policy(&self, policy: CachePolicy) -> Self
    where
        C: Clone,
    {
        Self {
            client: self.client.clone(),
            cache: self.cache.clone(),
            policy,
            tracer: self.tracer.clone(),
            live_enrichment: Arc::clone(&self.live_enrichment),
        }
    }

    /// Returns a reference to the configured [`DiskCache`].
    pub const fn cache(&self) -> &DiskCache {
        &self.cache
    }

    /// Returns a reference to the UI-agnostic [`RequestTracer`] recording API & cache calls.
    pub const fn tracer(&self) -> &RequestTracer {
        &self.tracer
    }

    fn record_trace(
        &self,
        endpoint: impl Into<String>,
        source: RequestSource,
        status_label: impl Into<String>,
        started: Instant,
        detail: Option<String>,
    ) {
        self.tracer.record(RequestTrace::new(
            endpoint,
            source,
            status_label,
            started.elapsed(),
            detail,
        ));
    }

    /// Downloads and caches an official MotoGP visual asset (`PNG`, `JPG`, `SVG`) with `ETag` revalidation,
    /// returning a local file path with the proper extension ready to open in an OS image viewer.
    pub async fn fetch_asset_file_cached(&self, url: &str) -> CoreResult<PathBuf> {
        let asset = self.fetch_asset_cached(url).await?;
        self.cache.materialize_asset_file(url, &asset)
    }

    /// Downloads and caches an official MotoGP visual asset (`PNG`, `JPG`, `SVG`) with `ETag` revalidation.
    pub async fn fetch_asset_cached(&self, url: &str) -> CoreResult<CachedAsset> {
        let started = Instant::now();
        let stale = match self.cache.read_asset(url, ASSET_TTL, self.policy)? {
            AssetCacheLookup::Fresh(asset) => {
                self.record_trace(url, RequestSource::CacheHit, "CACHE", started, None);
                return Ok(asset);
            }
            AssetCacheLookup::Stale(asset) => Some(asset),
            AssetCacheLookup::Miss => None,
        };

        if self.policy == CachePolicy::OfflineOnly {
            if let Some(asset) = stale {
                self.record_trace(
                    url,
                    RequestSource::StaleFallback,
                    "STALE",
                    started,
                    Some("offline".to_owned()),
                );
                return Ok(asset);
            }
            self.record_trace(url, RequestSource::Error, "OFFLINE", started, None);
            return Err(CoreError::OfflineCacheMiss {
                key: url.to_owned(),
            });
        }

        let if_none_match = stale.as_ref().and_then(|s| s.etag.as_ref());
        match self.client.fetch_asset(url, if_none_match).await {
            Ok(ConditionalResponse::NotModified) => {
                if let Some(asset) = stale {
                    let _ = self.cache.touch_asset(url, &asset);
                    self.record_trace(
                        url,
                        RequestSource::HttpNotModified,
                        "HTTP 304",
                        started,
                        None,
                    );
                    Ok(asset)
                } else {
                    self.record_trace(
                        url,
                        RequestSource::Error,
                        "HTTP 304",
                        started,
                        Some("cache miss".to_owned()),
                    );
                    Err(CoreError::OfflineCacheMiss {
                        key: url.to_owned(),
                    })
                }
            }
            Ok(ConditionalResponse::Fresh { data, etag }) => {
                let asset = CachedAsset {
                    bytes: data.bytes.to_vec(),
                    content_type: data.content_type,
                    etag,
                };
                if let Err(err) = self.cache.write_asset(url, &asset) {
                    debug!(url, error = %err, "failed to persist binary asset cache; returning fresh bytes");
                }
                self.record_trace(url, RequestSource::HttpOk, "HTTP 200", started, None);
                Ok(asset)
            }
            Err(api_err) => {
                let status_lbl = format_api_error_status(&api_err);
                if let Some(asset) = stale {
                    debug!(url, error = %api_err, "serving stale cached visual asset after API error");
                    self.record_trace(
                        url,
                        RequestSource::StaleFallback,
                        "STALE",
                        started,
                        Some(status_lbl),
                    );
                    return Ok(asset);
                }
                self.record_trace(url, RequestSource::Error, status_lbl, started, None);
                Err(CoreError::Api(api_err))
            }
        }
    }

    /// Lists all available championship seasons.
    pub async fn seasons(&self) -> CoreResult<Vec<Season>> {
        let dtos = self
            .cached_fetch("results:seasons", METADATA_TTL, || self.client.seasons())
            .await?;
        Ok(dtos
            .into_iter()
            .map(|dto| Season {
                id: dto.id,
                year: dto.year,
                is_current: dto.current,
            })
            .collect())
    }

    /// Resolves a season by explicit year, or picks the current / most recent season.
    pub async fn resolve_season(&self, year: Option<SeasonYear>) -> CoreResult<Season> {
        let seasons = self.seasons().await?;
        if let Some(target_year) = year {
            seasons
                .into_iter()
                .find(|s| s.year == target_year)
                .ok_or_else(|| CoreError::SeasonNotFound(target_year.to_string()))
        } else {
            seasons
                .iter()
                .find(|s| s.is_current)
                .or_else(|| seasons.first())
                .cloned()
                .ok_or_else(|| CoreError::SeasonNotFound("current".to_owned()))
        }
    }

    /// Lists categories available for a season.
    pub async fn categories(&self, season: &Season) -> CoreResult<Vec<Category>> {
        let key = format!("results:categories:{}", season.id);
        let ttl = season_ttl(season);
        let dtos = self
            .cached_fetch(&key, ttl, || self.client.categories(&season.id))
            .await?;
        Ok(dtos
            .into_iter()
            .map(|dto| Category {
                id: dto.id,
                name: dto.name,
                legacy_id: dto.legacy_id,
            })
            .collect())
    }

    /// Resolves a category by name/slug (e.g., `"motogp"`, `"moto2"`, `"moto3"`, `"motoe"`), defaulting to MotoGP.
    pub async fn resolve_category(
        &self,
        season: &Season,
        query: Option<&str>,
    ) -> CoreResult<Category> {
        let categories = self.categories(season).await?;
        let target = normalize_category_slug(query.unwrap_or("motogp"));

        if let Some(found) = categories.iter().find(|cat| {
            let clean = normalize_category_slug(&cat.name);
            clean == target || clean.contains(&target)
        }) {
            return Ok(found.clone());
        }

        if query.is_none()
            && let Some(premier) = categories
                .iter()
                .find(|c| c.legacy_id == Some(3))
                .or_else(|| categories.first())
        {
            return Ok(premier.clone());
        }

        Err(CoreError::CategoryNotFound(target))
    }

    /// Fetches the season calendar (Grands Prix, and optionally official tests).
    pub async fn calendar(
        &self,
        season_year: Option<SeasonYear>,
        include_tests: bool,
    ) -> CoreResult<(Season, Vec<EventSummary>)> {
        let season = self.resolve_season(season_year).await?;
        let key = format!("results:events:{}", season.id);
        let ttl = season_ttl(&season);
        let dtos = self
            .cached_fetch(&key, ttl, || self.client.events(&season.id, None))
            .await?;

        let mut events: Vec<EventSummary> = dtos
            .into_iter()
            .filter(|ev| include_tests || !ev.test)
            .map(map_event_summary)
            .collect();

        // Best-effort enrichment of participating categories from Broadcast `/events` (especially useful for Tests).
        let bc_key = format!("broadcast:events:{}", season.year);
        if let Ok(bc_events) = self
            .cached_fetch::<Vec<BroadcastEventDto>, _, _>(&bc_key, ttl, || {
                self.client.broadcast_events(season.year)
            })
            .await
        {
            enrich_event_categories(&mut events, &bc_events);
        }

        Ok((season, events))
    }

    /// Fetches full details for a single Grand Prix weekend, including dynamic [`WeekendFormat`]
    /// detection (historical pre-2023, 2023–2026, 2027+, MotoE, Tests) and starting grid.
    ///
    /// When `event_query` is `None`, automatically selects the currently live event, or otherwise
    /// the most recent finished/started event in the resolved season (falling back to the next upcoming event).
    pub async fn event_detail(
        &self,
        event_query: Option<&str>,
        season_year: Option<SeasonYear>,
        category_query: Option<&str>,
    ) -> CoreResult<EventDetail> {
        let (season, events) = self.calendar(season_year, true).await?;
        let event = resolve_event(&events, event_query, Utc::now().date_naive())?;
        let category = self.resolve_category(&season, category_query).await?;
        let ttl = season_ttl(&season);

        let sessions_key = format!("results:sessions:{}:{}", event.id, category.id);
        let session_dtos = self
            .cached_fetch(&sessions_key, ttl, || {
                self.client.sessions(&event.id, &category.id)
            })
            .await?;

        let kind_pairs: Vec<_> = session_dtos.iter().map(|s| (s.kind(), s.number)).collect();
        let weekend_format = WeekendFormat::detect(
            season.year.value(),
            category.legacy_id,
            event.is_test,
            &kind_pairs,
        );

        let mut sessions: Vec<SessionSummary> = session_dtos
            .into_iter()
            .map(|dto| map_session_summary(&dto, weekend_format))
            .collect();

        let palette = self.load_color_palette(&season, &category).await;

        let grid_dtos = if event.is_test {
            Vec::new()
        } else {
            let grid_key = format!("results:grid:{}:{}", event.id, category.id);
            self.cached_fetch(&grid_key, ttl, || {
                self.client.event_grid(&event.id, &category.id)
            })
            .await
            .unwrap_or_default()
        };

        let starting_grid = grid_dtos
            .into_iter()
            .map(|g| map_grid_entry(&g, &palette))
            .collect();

        let enrichment = self.load_event_broadcast_enrichment(&event, ttl).await;
        enrich_session_broadcast_times(&mut sessions, &enrichment.broadcasts, &category);

        Ok(EventDetail {
            season_year: season.year,
            category_name: category.name,
            event,
            weekend_format,
            sessions,
            starting_grid,
            flag_image_url: enrichment.flag_image_url,
            circuit_image_url: enrichment.circuit_image_url,
            circuit_specs: enrichment.circuit_specs,
        })
    }

    /// Fetches full session classification enriched with official MotoGP colors and [`WeekendFormat`].
    ///
    /// When `event_query` is `None`, automatically targets the currently live or most recent event.
    pub async fn session_classification(
        &self,
        session_query: &str,
        event_query: Option<&str>,
        season_year: Option<SeasonYear>,
        category_query: Option<&str>,
    ) -> CoreResult<SessionClassification> {
        let (season, events) = self.calendar(season_year, true).await?;
        let event = resolve_event(&events, event_query, Utc::now().date_naive())?;
        let category = self.resolve_category(&season, category_query).await?;
        let ttl = season_ttl(&season);

        let sessions_key = format!("results:sessions:{}:{}", event.id, category.id);
        let session_dtos = self
            .cached_fetch(&sessions_key, ttl, || {
                self.client.sessions(&event.id, &category.id)
            })
            .await?;

        let kind_pairs: Vec<_> = session_dtos.iter().map(|s| (s.kind(), s.number)).collect();
        let weekend_format = WeekendFormat::detect(
            season.year.value(),
            category.legacy_id,
            event.is_test,
            &kind_pairs,
        );

        let matched_dto = match_session(&session_dtos, session_query)?;
        let session = map_session_summary(&matched_dto, weekend_format);

        let cls_key = format!("results:classification:{}:{}", session.id, event.is_test);
        let cls_dto: SessionClassificationResponseDto = self
            .cached_fetch(&cls_key, ttl, || {
                self.client
                    .session_classification(&session.id, event.is_test)
            })
            .await?;

        let has_top_speed = cls_dto.classification.iter().any(|e| e.top_speed.is_some());
        let speed_kind = if has_top_speed || !session.kind.is_race() {
            SpeedKind::Top
        } else {
            SpeedKind::Average
        };

        let palette = self.load_color_palette(&season, &category).await;
        let rows = cls_dto
            .classification
            .into_iter()
            .map(|entry| {
                let time_or_best_lap = entry.primary_time().map(ToOwned::to_owned);
                let iso = entry.rider.country.as_ref().and_then(|c| c.iso.clone());
                let flag_emoji = iso.as_deref().and_then(flag_emoji_from_iso);
                let team_name = entry.team.as_ref().and_then(|t| t.name.clone());
                let team_legacy = entry.team.as_ref().and_then(|t| t.legacy_id);
                let constructor_name = entry.constructor.as_ref().and_then(|c| c.name.clone());
                let color = palette.lookup_rider_or_team(
                    entry
                        .rider
                        .riders_api_uuid
                        .as_ref()
                        .map(gpterm_api::RiderUuid::as_str),
                    team_legacy,
                    team_name.as_deref(),
                    constructor_name.as_deref(),
                );
                let status = normalize_classification_status(entry.status.as_deref());
                let raw_gap = entry.gap.and_then(|g| g.first);
                let gap_first = if entry.position.is_none()
                    && raw_gap.as_deref().map(str::trim) == Some("0.000")
                {
                    None
                } else {
                    raw_gap
                };
                let speed_kmh = entry.top_speed.or(entry.average_speed).filter(|&s| s > 0.0);
                ClassificationRow {
                    position: entry.position,
                    rider_number: entry.rider.number,
                    rider_name: entry.rider.full_name.unwrap_or_default(),
                    country_iso: iso,
                    flag_emoji,
                    team_name,
                    constructor_name,
                    time_or_best_lap,
                    gap_first,
                    total_laps: entry.total_laps,
                    speed_kmh,
                    points: entry.points,
                    status,
                    color,
                }
            })
            .collect();

        Ok(SessionClassification {
            season_year: season.year,
            category_name: category.name,
            event_name: event.name,
            session,
            weekend_format,
            speed_kind,
            rows,
            pdf_url: cls_dto.file,
        })
    }

    /// Fetches World Championship Rider Standings via MotoGP API `v2/results/world-standings`,
    /// enriched with official MotoGP team colors.
    pub async fn rider_standings(
        &self,
        season_year: Option<SeasonYear>,
        category_query: Option<&str>,
    ) -> CoreResult<RiderStandings> {
        let season = self.resolve_season(season_year).await?;
        let category = self.resolve_category(&season, category_query).await?;
        let (dto, api_blocked) = self
            .fetch_world_standings_dto(&season, &category, WorldStandingKind::Rider)
            .await?;
        let palette = self.load_color_palette(&season, &category).await;

        let rows = dto
            .classification
            .rider
            .into_iter()
            .enumerate()
            .map(|(idx, entry)| {
                let iso = entry.rider.country.as_ref().and_then(|c| c.iso.clone());
                let flag_emoji = iso.as_deref().and_then(flag_emoji_from_iso);
                let team_name = entry
                    .team_name
                    .clone()
                    .or_else(|| entry.team.as_ref().and_then(|t| t.name.clone()));
                let team_legacy = entry.team.as_ref().and_then(|t| t.legacy_id);
                let constructor_name = entry.constructor.as_ref().and_then(|c| c.name.clone());
                let color = palette.lookup_rider_or_team(
                    entry
                        .rider
                        .riders_api_uuid
                        .as_ref()
                        .map(gpterm_api::RiderUuid::as_str),
                    team_legacy,
                    team_name.as_deref(),
                    constructor_name.as_deref(),
                );
                let fallback_pos = u32::try_from(idx + 1).unwrap_or(u32::MAX);
                RiderStandingRow {
                    position: entry.position.unwrap_or(fallback_pos),
                    rider_number: entry.rider.number,
                    rider_name: entry.rider.full_name.unwrap_or_default(),
                    country_iso: iso,
                    flag_emoji,
                    team_name,
                    constructor_name,
                    points: entry.points.unwrap_or(0.0),
                    race_wins: entry.race_wins.unwrap_or(0),
                    podiums: entry.podiums.unwrap_or(0),
                    sprint_wins: entry.sprint_wins.unwrap_or(0),
                    color,
                }
            })
            .collect();

        Ok(RiderStandings {
            season_year: season.year,
            category_name: category.name,
            rows,
            pdf_url: dto.files.and_then(|f| f.pdf),
            api_blocked,
        })
    }

    /// Fetches BMW M Award Qualifying Standings enriched with official MotoGP team colors.
    pub async fn bmw_award_standings(
        &self,
        season_year: Option<SeasonYear>,
    ) -> CoreResult<BmwAwardStandings> {
        let season = self.resolve_season(season_year).await?;
        let key = format!("results:standings:bmwaward:{}", season.id);
        let ttl = season_ttl(&season);
        let (dto, api_blocked): (BmwAwardResponseDto, bool) = match self
            .cached_fetch(&key, ttl, || self.client.bmw_award_standings(&season.id))
            .await
        {
            Ok(data) => (data, false),
            Err(CoreError::Api(ApiError::NotFound { .. })) => {
                (BmwAwardResponseDto::default(), false)
            }
            Err(CoreError::Api(ApiError::UnexpectedStatus { status: 424, .. })) => {
                (BmwAwardResponseDto::default(), true)
            }
            Err(err) => return Err(err),
        };

        let palette = match self.resolve_category(&season, Some("motogp")).await {
            Ok(cat) => self.load_color_palette(&season, &cat).await,
            Err(_) => ColorPaletteIndex::default(),
        };

        let rows = dto
            .classification
            .into_iter()
            .enumerate()
            .map(|(idx, entry)| {
                let iso = entry
                    .rider
                    .country
                    .as_ref()
                    .and_then(|c| c.iso.clone())
                    .or(entry.country_short_name);
                let flag_emoji = iso.as_deref().and_then(flag_emoji_from_iso);
                let team_name = entry.team.as_ref().and_then(|t| t.name.clone());
                let team_legacy = entry.team.as_ref().and_then(|t| t.legacy_id);
                let constructor_name = entry.constructor.as_ref().and_then(|c| c.name.clone());
                let color = palette.lookup_rider_or_team(
                    entry
                        .rider
                        .riders_api_uuid
                        .as_ref()
                        .map(gpterm_api::RiderUuid::as_str),
                    team_legacy,
                    team_name.as_deref(),
                    constructor_name.as_deref(),
                );
                let fallback_pos = u32::try_from(idx + 1).unwrap_or(u32::MAX);
                BmwAwardRow {
                    position: entry.position.unwrap_or(fallback_pos),
                    rider_number: entry.rider.number,
                    rider_name: entry.rider.full_name.unwrap_or_default(),
                    country_iso: iso,
                    flag_emoji,
                    team_name,
                    constructor_name,
                    points: entry.points.unwrap_or(0.0),
                    color,
                }
            })
            .collect();

        Ok(BmwAwardStandings {
            season_year: season.year,
            rows,
            pdf_url: dto.file,
            api_blocked,
        })
    }

    /// Fetches official FIM Teams Championship Standings via `v2/results/world-standings?type=team`
    /// (`is_derived: false`), falling back to rider-based aggregation (`is_derived: true`) only when
    /// native team standings are unavailable for older historical seasons.
    pub async fn team_standings(
        &self,
        season_year: Option<SeasonYear>,
        category_query: Option<&str>,
    ) -> CoreResult<GroupStandings> {
        let season = self.resolve_season(season_year).await?;
        let category = self.resolve_category(&season, category_query).await?;
        let (dto, api_blocked) = self
            .fetch_world_standings_dto(&season, &category, WorldStandingKind::Team)
            .await?;

        if !dto.classification.team.is_empty() {
            let palette = self.load_color_palette(&season, &category).await;
            let rows = dto
                .classification
                .team
                .into_iter()
                .enumerate()
                .map(|(idx, entry)| {
                    let name = entry.team.unwrap_or_default();
                    let fallback_pos = u32::try_from(idx + 1).unwrap_or(u32::MAX);
                    GroupStandingRow {
                        position: entry.position.or(entry.ordering).unwrap_or(fallback_pos),
                        color: palette.lookup_rider_or_team(None, None, Some(&name), None),
                        name,
                        subtitle: None,
                        points: entry.points.unwrap_or(0.0),
                        race_wins: 0,
                        sprint_wins: 0,
                    }
                })
                .collect();
            return Ok(GroupStandings {
                season_year: season.year,
                category_name: category.name,
                is_derived: false,
                rows,
                pdf_url: dto.files.and_then(|f| f.pdf),
                api_blocked,
            });
        }

        if api_blocked {
            return Ok(GroupStandings {
                season_year: season.year,
                category_name: category.name,
                is_derived: false,
                rows: Vec::new(),
                pdf_url: None,
                api_blocked: true,
            });
        }

        // Graceful fallback for historical seasons lacking native v2 team standings.
        let riders = self
            .rider_standings(Some(season.year), Some(&category.name))
            .await?;
        let mut by_team: HashMap<String, GroupStandingRow> = HashMap::new();
        for row in riders.rows {
            let Some(team_name) = row.team_name.filter(|t| !t.trim().is_empty()) else {
                continue;
            };
            let entry = by_team
                .entry(team_name.clone())
                .or_insert_with(|| GroupStandingRow {
                    position: 0,
                    name: team_name,
                    subtitle: row.constructor_name.clone(),
                    points: 0.0,
                    race_wins: 0,
                    sprint_wins: 0,
                    color: row.color,
                });
            entry.points += row.points;
            entry.race_wins += row.race_wins;
            entry.sprint_wins += row.sprint_wins;
            if entry.color.is_none() {
                entry.color = row.color;
            }
        }

        let rows = rank_group_rows(by_team.into_values().collect());
        Ok(GroupStandings {
            season_year: riders.season_year,
            category_name: riders.category_name,
            is_derived: true,
            rows,
            pdf_url: riders.pdf_url,
            api_blocked: riders.api_blocked,
        })
    }

    /// Fetches official FIM Constructors Championship Standings via
    /// `v2/results/world-standings?type=constructor` (`is_derived: false`), falling back to
    /// rider-based aggregation (`is_derived: true`) only when native standings are unavailable.
    pub async fn constructor_standings(
        &self,
        season_year: Option<SeasonYear>,
        category_query: Option<&str>,
    ) -> CoreResult<GroupStandings> {
        let season = self.resolve_season(season_year).await?;
        let category = self.resolve_category(&season, category_query).await?;
        let (dto, api_blocked) = self
            .fetch_world_standings_dto(&season, &category, WorldStandingKind::Constructor)
            .await?;
        let palette = self.load_color_palette(&season, &category).await;

        if !dto.classification.constructor.is_empty() {
            let rows = dto
                .classification
                .constructor
                .into_iter()
                .enumerate()
                .map(|(idx, entry)| {
                    let name = entry.constructor.and_then(|c| c.name).unwrap_or_default();
                    let fallback_pos = u32::try_from(idx + 1).unwrap_or(u32::MAX);
                    GroupStandingRow {
                        position: entry.position.or(entry.ordering).unwrap_or(fallback_pos),
                        color: palette.lookup_constructor(&name),
                        name,
                        subtitle: None,
                        points: entry.points.unwrap_or(0.0),
                        race_wins: 0,
                        sprint_wins: 0,
                    }
                })
                .collect();
            return Ok(GroupStandings {
                season_year: season.year,
                category_name: category.name,
                is_derived: false,
                rows,
                pdf_url: dto.files.and_then(|f| f.pdf),
                api_blocked,
            });
        }

        if api_blocked {
            return Ok(GroupStandings {
                season_year: season.year,
                category_name: category.name,
                is_derived: false,
                rows: Vec::new(),
                pdf_url: None,
                api_blocked: true,
            });
        }

        let riders = self
            .rider_standings(Some(season.year), Some(&category.name))
            .await?;
        let mut by_ctor: HashMap<String, GroupStandingRow> = HashMap::new();
        for row in riders.rows {
            let Some(ctor_name) = row.constructor_name.filter(|c| !c.trim().is_empty()) else {
                continue;
            };
            let entry = by_ctor
                .entry(ctor_name.clone())
                .or_insert_with(|| GroupStandingRow {
                    position: 0,
                    name: ctor_name.clone(),
                    subtitle: None,
                    points: 0.0,
                    race_wins: 0,
                    sprint_wins: 0,
                    color: palette.lookup_constructor(&ctor_name).or(row.color),
                });
            entry.points += row.points;
            entry.race_wins += row.race_wins;
            entry.sprint_wins += row.sprint_wins;
        }

        let rows = rank_group_rows(by_ctor.into_values().collect());
        Ok(GroupStandings {
            season_year: riders.season_year,
            category_name: riders.category_name,
            is_derived: true,
            rows,
            pdf_url: riders.pdf_url,
            api_blocked: riders.api_blocked,
        })
    }

    /// Fetches official riders roster for `season_year` and `category_query`.
    ///
    /// Because Pulselive's `GET /riders?seasonYear=...` endpoint ignores `seasonYear` and always
    /// returns the current active grid, GPterm builds historical per-season rosters from
    /// `GET /teams?categoryUuid=...&seasonYear=...` (which embeds complete `BroadcastRiderDto`
    /// entries with exact season teams, bikes, and official colors) and falls back to `/riders`
    /// only when `/teams` has no entries for that season.
    pub async fn riders(
        &self,
        season_year: Option<SeasonYear>,
        category_query: Option<&str>,
    ) -> CoreResult<(SeasonYear, Vec<RiderProfile>)> {
        let season = self.resolve_season(season_year).await?;
        let ttl = season_ttl(&season);

        let target_cats: Vec<(String, CategoryUuid)> = if let Some(q) = category_query {
            let cat = self.resolve_category(&season, Some(q)).await?;
            broadcast_teams_category_uuid(&cat)
                .map(|uuid| vec![(cat.name, uuid)])
                .unwrap_or_default()
        } else {
            self.categories(&season)
                .await
                .unwrap_or_default()
                .into_iter()
                .filter_map(|cat| broadcast_teams_category_uuid(&cat).map(|uuid| (cat.name, uuid)))
                .collect()
        };

        let mut profiles = Vec::new();
        let mut seen_keys = std::collections::HashSet::new();
        let mut last_err: Option<CoreError> = None;
        for (cat_name, broadcast_cat_id) in &target_cats {
            let key = format!("broadcast:teams:{}:{}", broadcast_cat_id, season.year);
            let team_dtos = match self
                .cached_fetch(&key, ttl, || {
                    self.client.broadcast_teams(broadcast_cat_id, season.year)
                })
                .await
            {
                Ok(dtos) => dtos,
                Err(CoreError::Api(ApiError::NotFound { .. })) => continue,
                Err(err) => {
                    last_err = Some(err);
                    continue;
                }
            };
            append_team_riders(
                team_dtos,
                cat_name,
                season.year,
                &mut seen_keys,
                &mut profiles,
            );
        }

        // Fallback to `/riders` only for the active/current season when Broadcast `/teams`
        // has no entries yet (`GET /riders` ignores `seasonYear` and always returns the active
        // grid). For historical seasons, propagate non-404 errors when nothing loaded.
        if profiles.is_empty() {
            if season.is_current {
                let key = format!("broadcast:riders:{}", season.year);
                let dtos = self
                    .cached_fetch(&key, ttl, || self.client.broadcast_riders(season.year))
                    .await?;
                profiles = map_broadcast_riders_fallback(dtos, category_query);
            } else if let Some(err) = last_err {
                return Err(err);
            }
        }

        profiles.sort_by_key(|r| (r.number.unwrap_or(u32::MAX), r.full_name.clone()));
        Ok((season.year, profiles))
    }

    /// Fetches up to `limit` most recent completed GP championship seasons for a rider across
    /// **all** categories (`MotoGP™`, `Moto2™`, `Moto3™`, `MotoE™`, …) strictly prior to
    /// `before_season` via `GET /riders/{legacyId}/statistics`.
    ///
    /// Automatically handles rookies promoted from Moto2/Moto3 (returning their exact lower-class
    /// category slugs for Standings deep-linking) as well as riders returning after multi-year
    /// gaps outside Grand Prix racing, while skipping zero-start reserve listings.
    pub async fn rider_championship_history(
        &self,
        legacy_id: u64,
        before_season: SeasonYear,
        limit: usize,
    ) -> CoreResult<Vec<ChampionshipHistoryEntry>> {
        let key = format!("broadcast:rider-stats:{legacy_id}");
        let stats = self
            .cached_fetch(&key, METADATA_TTL, || {
                self.client.rider_statistics(legacy_id)
            })
            .await?;

        let mut entries: Vec<ChampionshipHistoryEntry> = stats
            .into_iter()
            .filter_map(|row| {
                let year = row.season?;
                if year >= before_season.value() {
                    return None;
                }
                let points = row.points.unwrap_or(0.0);
                // Skip reserve/test entries with zero starts, zero points, and no ranking.
                if row.starts == 0 && row.position.is_none() && points <= 0.0 {
                    return None;
                }
                let category_name = row.category.unwrap_or_else(|| "MotoGP™".to_owned());
                let category_slug = normalize_category_slug(&category_name);
                Some(ChampionshipHistoryEntry {
                    season_year: SeasonYear::new(year),
                    category_name,
                    category_slug,
                    position: row.position,
                    points,
                    constructor_name: row.constructor,
                    starts: Some(row.starts),
                    wins: row.first_position,
                    matched_name: row.rider,
                })
            })
            .collect();

        entries.sort_by_key(|a| std::cmp::Reverse(a.season_year.value()));
        let mut seen = std::collections::HashSet::new();
        entries.retain(|e| seen.insert((e.season_year.value(), e.category_slug.clone())));
        entries.truncate(limit);
        Ok(entries)
    }

    /// Fetches up to `limit` most recent previous team championship finishes for `team_name`
    /// in `category_query` strictly prior to `before_season`, bridging Broadcast `legacy_id` across
    /// seasons when available (e.g., `Trackhouse` ↔ `CryptoDATA RNF` via `legacy_id: 46`) and
    /// falling back to canonical MotoGP franchise & sponsor-resilient matching.
    pub async fn team_championship_history(
        &self,
        team_name: &str,
        team_legacy_id: Option<u32>,
        category_query: Option<&str>,
        before_season: SeasonYear,
        limit: usize,
    ) -> CoreResult<Vec<ChampionshipHistoryEntry>> {
        let seasons = self.seasons().await?;
        let mut prior_years: Vec<SeasonYear> = seasons
            .into_iter()
            .map(|s| s.year)
            .filter(|y| y.value() < before_season.value())
            .collect();
        prior_years.sort_by_key(|a| std::cmp::Reverse(a.value()));
        prior_years.dedup();

        let mut results = Vec::new();
        for year in prior_years.into_iter().take(limit.saturating_add(2)) {
            if results.len() >= limit {
                break;
            }
            let Ok(standings) = self.team_standings(Some(year), category_query).await else {
                continue;
            };
            // First try matching via Broadcast `legacy_id` for that exact season (survives full
            // title-sponsor renames like `CryptoDATA RNF` -> `Trackhouse` on legacy_id 46).
            let legacy_name = if let Some(lid) = team_legacy_id {
                self.lookup_broadcast_team_name_by_legacy_id(year, category_query, lid)
                    .await
            } else {
                None
            };
            let matched = legacy_name
                .as_deref()
                .and_then(|hist_name| find_matching_team_row(&standings.rows, hist_name))
                .or_else(|| find_matching_team_row(&standings.rows, team_name));
            if let Some(row) = matched {
                let category_slug = normalize_category_slug(&standings.category_name);
                results.push(ChampionshipHistoryEntry {
                    season_year: standings.season_year,
                    category_name: standings.category_name,
                    category_slug,
                    position: Some(row.position),
                    points: row.points,
                    constructor_name: row.subtitle.clone(),
                    starts: None,
                    wins: row.race_wins,
                    matched_name: Some(row.name.clone()),
                });
            }
        }
        Ok(results)
    }

    async fn lookup_broadcast_team_name_by_legacy_id(
        &self,
        season_year: SeasonYear,
        category_query: Option<&str>,
        legacy_id: u32,
    ) -> Option<String> {
        let season = self.resolve_season(Some(season_year)).await.ok()?;
        let category = self.resolve_category(&season, category_query).await.ok()?;
        let broadcast_cat_id = broadcast_teams_category_uuid(&category)?;
        let key = format!("broadcast:teams:{}:{}", broadcast_cat_id, season.year);
        let ttl = season_ttl(&season);
        let dtos = self
            .cached_fetch(&key, ttl, || {
                self.client.broadcast_teams(&broadcast_cat_id, season.year)
            })
            .await
            .ok()?;
        dtos.into_iter()
            .find(|t| t.legacy_id == Some(legacy_id))
            .and_then(|t| t.name)
    }

    /// Fetches official teams roster from Broadcast API (with official hex colors and riders).
    pub async fn teams(
        &self,
        season_year: Option<SeasonYear>,
        category_query: Option<&str>,
    ) -> CoreResult<(SeasonYear, String, Vec<TeamProfile>)> {
        let season = self.resolve_season(season_year).await?;
        let category = self.resolve_category(&season, category_query).await?;
        let Some(broadcast_cat_id) = broadcast_teams_category_uuid(&category) else {
            return Ok((season.year, category.name, Vec::new()));
        };

        let key = format!("broadcast:teams:{}:{}", broadcast_cat_id, season.year);
        let ttl = season_ttl(&season);
        let dtos = match self
            .cached_fetch(&key, ttl, || {
                self.client.broadcast_teams(&broadcast_cat_id, season.year)
            })
            .await
        {
            Ok(dtos) => dtos,
            Err(CoreError::Api(ApiError::NotFound { .. })) => Vec::new(),
            Err(err) => return Err(err),
        };

        let teams = dtos
            .into_iter()
            .map(|dto| {
                let color = OfficialColorPair::from_api_hex(
                    dto.color.as_deref(),
                    dto.text_color.as_deref(),
                );
                let rider_names = dto
                    .riders
                    .into_iter()
                    .map(|r| {
                        format!(
                            "{} {}",
                            r.name.as_deref().unwrap_or_default().trim(),
                            r.surname.as_deref().unwrap_or_default().trim()
                        )
                        .trim()
                        .to_owned()
                    })
                    .filter(|n| !n.is_empty())
                    .collect();
                TeamProfile {
                    id: dto.id,
                    legacy_id: dto.legacy_id,
                    name: dto.name.unwrap_or_default(),
                    constructor_name: dto.constructor.and_then(|c| c.name),
                    team_type: dto.team_type,
                    color,
                    rider_names,
                    picture_url: dto.picture.or(dto.background_picture),
                }
            })
            .collect();

        Ok((season.year, category.name, teams))
    }

    /// Fetches a real-time live timing snapshot (never served from disk cache).
    pub async fn live_timing(&self) -> CoreResult<LiveTimingSnapshot> {
        let feed = self.fetch_live_timing_feed().await?;
        let session_kind = feed.head.session_kind();
        let is_live = feed.head.is_session_live();
        let country_iso = feed
            .event
            .as_ref()
            .and_then(|e| e.circuit.as_ref())
            .and_then(|c| c.iso_code.clone());
        let flag_emoji = country_iso.as_deref().and_then(flag_emoji_from_iso);
        let circuit_asset_url = feed
            .event
            .as_ref()
            .and_then(|e| e.circuit.as_ref())
            .and_then(|c| c.asset.clone());
        let riders = map_live_rider_rows(&feed);

        let category = feed
            .head
            .category
            .clone()
            .unwrap_or_else(|| "MotoGP".to_owned());
        let event_shortname = feed
            .head
            .event_shortname
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                feed.event
                    .as_ref()
                    .and_then(|e| e.shortname.clone())
                    .filter(|s| !s.trim().is_empty())
            });
        let season_year = feed
            .event
            .as_ref()
            .and_then(|e| e.season)
            .map(SeasonYear::new);
        let circuit_name = feed.head.circuit_name.unwrap_or_default();
        let session_shortname = feed.head.session_shortname.clone().unwrap_or_default();

        let weather = self
            .lookup_live_session_weather(
                season_year,
                event_shortname.as_deref(),
                &category,
                &session_shortname,
            )
            .await;
        let (active_schedule_slot, next_up, circuit_specs) = self
            .lookup_live_schedule_and_specs(event_shortname.as_deref(), &circuit_name, Utc::now())
            .await;

        Ok(LiveTimingSnapshot {
            category,
            event_name: feed
                .head
                .event_tv_name
                .or_else(|| feed.event.as_ref().and_then(|e| e.name.clone()))
                .unwrap_or_default(),
            event_short_name: event_shortname,
            season_year,
            circuit_name,
            session_shortname,
            session_name: feed
                .head
                .session_name
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            session_kind,
            is_live,
            status_code: feed.head.session_status_id,
            date_formatted: feed
                .head
                .date_formated
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            total_laps: feed.head.num_laps.filter(|&n| n > 0),
            remaining: feed.head.remaining,
            country_iso,
            flag_emoji,
            circuit_asset_url,
            circuit_specs,
            weather,
            active_schedule_slot,
            next_up,
            riders,
        })
    }

    async fn fetch_live_timing_feed(
        &self,
    ) -> CoreResult<gpterm_api::models::live_timing::LiveTimingFeedDto> {
        const LIVE_ENDPOINT: &str = "/motogp/v1/timing-gateway/livetiming-lite";
        let started = Instant::now();
        if self.policy == CachePolicy::OfflineOnly {
            self.record_trace(
                LIVE_ENDPOINT,
                RequestSource::Error,
                "OFFLINE",
                started,
                None,
            );
            return Err(CoreError::OfflineCacheMiss {
                key: "timing-gateway/livetiming-lite".to_owned(),
            });
        }
        match self.client.live_timing_lite().await {
            Ok(feed) => {
                self.record_trace(
                    LIVE_ENDPOINT,
                    RequestSource::HttpOk,
                    "HTTP 200",
                    started,
                    None,
                );
                Ok(feed)
            }
            Err(api_err) => {
                self.record_trace(
                    LIVE_ENDPOINT,
                    RequestSource::Error,
                    format_api_error_status(&api_err),
                    started,
                    None,
                );
                Err(CoreError::Api(api_err))
            }
        }
    }

    async fn lookup_live_session_weather(
        &self,
        season_year: Option<SeasonYear>,
        event_short: Option<&str>,
        category: &str,
        session_short: &str,
    ) -> Option<TrackWeather> {
        let short = event_short?.trim();
        if short.is_empty() || session_short.trim().is_empty() {
            return None;
        }
        let cache_key: LiveWeatherCacheKey = (
            season_year.map(SeasonYear::value),
            normalize_lookup_key(short),
            normalize_lookup_key(category),
            normalize_lookup_key(session_short),
        );
        if self.policy != CachePolicy::ForceRefresh
            && let Ok(guard) = self.live_enrichment.lock()
            && let Some((ref cached_key, cached_at, ref cached_weather)) = guard.weather
            && *cached_key == cache_key
            && cached_at.elapsed() < LIVE_ENRICHMENT_TTL
        {
            return cached_weather.clone();
        }

        // Lightweight path: resolve ONLY `seasons -> events -> categories -> sessions`
        // (zero `/grid`, zero `/riders`, zero `/teams`, zero `broadcast_event` requests).
        let fetched_weather = self
            .fetch_live_session_weather_light(season_year, short, category, session_short)
            .await;

        if let Ok(mut guard) = self.live_enrichment.lock() {
            guard.weather = Some((cache_key, Instant::now(), fetched_weather.clone()));
        }
        fetched_weather
    }

    async fn fetch_live_session_weather_light(
        &self,
        season_year: Option<SeasonYear>,
        event_short: &str,
        category_query: &str,
        session_short: &str,
    ) -> Option<TrackWeather> {
        let season = self.resolve_season(season_year).await.ok()?;
        let ttl = season_ttl(&season);
        let events_key = format!("results:events:{}", season.id);
        let event_dtos = self
            .cached_fetch(&events_key, ttl, || self.client.events(&season.id, None))
            .await
            .ok()?;
        let events: Vec<EventSummary> = event_dtos.into_iter().map(map_event_summary).collect();
        let event = resolve_event(&events, Some(event_short), Utc::now().date_naive()).ok()?;
        let category = self
            .resolve_category(&season, Some(category_query))
            .await
            .ok()?;
        let sessions_key = format!("results:sessions:{}:{}", event.id, category.id);
        let session_dtos = self
            .cached_fetch(&sessions_key, ttl, || {
                self.client.sessions(&event.id, &category.id)
            })
            .await
            .ok()?;

        let target = normalize_lookup_key(session_short);
        session_dtos
            .into_iter()
            .find(|dto| normalize_lookup_key(&dto.short_label()) == target)
            .and_then(|dto| map_session_weather(dto.condition.as_ref()))
            .filter(|w| !w.is_empty())
    }

    async fn load_live_broadcast_events(&self, current_year: u16) -> Vec<BroadcastEventDto> {
        if self.policy != CachePolicy::ForceRefresh
            && let Ok(guard) = self.live_enrichment.lock()
            && let Some((cached_year, cached_at, ref events)) = guard.broadcast_events
            && cached_year == current_year
            && cached_at.elapsed() < LIVE_ENRICHMENT_TTL
        {
            return events.clone();
        }

        let mut all_events = Vec::new();
        for year_raw in [current_year, current_year.saturating_add(1)] {
            let year = SeasonYear::new(year_raw);
            let key = format!("broadcast:events:{year}");
            if let Ok(events) = self
                .cached_fetch::<Vec<BroadcastEventDto>, _, _>(&key, CURRENT_SEASON_TTL, || {
                    self.client.broadcast_events(year)
                })
                .await
            {
                all_events.extend(events);
            }
        }

        if let Ok(mut guard) = self.live_enrichment.lock() {
            guard.broadcast_events = Some((current_year, Instant::now(), all_events.clone()));
        }
        all_events
    }

    async fn lookup_live_schedule_and_specs(
        &self,
        current_event_short: Option<&str>,
        current_circuit_name: &str,
        now: DateTime<Utc>,
    ) -> (
        Option<UpcomingSchedule>,
        Option<UpcomingSchedule>,
        Option<CircuitSpecs>,
    ) {
        let current_year = u16::try_from(now.year()).unwrap_or(2026);
        let all_events = self.load_live_broadcast_events(current_year).await;

        let circuit_specs =
            find_circuit_specs_for_live(&all_events, current_event_short, current_circuit_name);
        let mut active_slot =
            select_active_sport_slot_from_broadcast_events(&all_events, current_event_short, now);

        if let Some(mut upcoming) =
            select_next_upcoming_from_broadcast_events(&all_events, current_event_short, now)
        {
            // If we only have the event summary without detailed broadcasts, try fetching the event detail once.
            if upcoming.session_label.is_none()
                && let Some(ev_id) = all_events
                    .iter()
                    .find(|e| {
                        e.shortname.as_deref() == upcoming.event_short_name.as_deref()
                            && e.name.as_deref() == Some(upcoming.event_name.as_str())
                    })
                    .and_then(|e| e.id.as_ref())
            {
                let key = format!("broadcast:event:{ev_id}");
                if let Ok(detail) = self
                    .cached_fetch::<BroadcastEventDto, _, _>(&key, CURRENT_SEASON_TTL, || {
                        self.client.broadcast_event(ev_id)
                    })
                    .await
                {
                    if active_slot.is_none() {
                        active_slot = select_active_sport_slot_from_broadcast_events(
                            std::slice::from_ref(&detail),
                            current_event_short,
                            now,
                        );
                    }
                    if let Some(slot) = earliest_future_sport_slot(&detail.broadcasts, now) {
                        upcoming.category_name =
                            slot.category.as_ref().and_then(|c| c.name.clone());
                        upcoming.session_label =
                            slot.shortname.clone().or_else(|| slot.name.clone());
                        upcoming.start_iso.clone_from(&slot.date_start);
                        upcoming.end_iso.clone_from(&slot.date_end);
                    }
                }
            }
            return (active_slot, Some(upcoming), circuit_specs);
        }

        // Fallback to Results calendar dates if Broadcast `/events` returned no future slots.
        if let Ok((_season, events)) = self.calendar(None, true).await {
            let today = now.date_naive();
            if let Some(ev) = events.into_iter().find(|e| {
                e.date_start
                    .as_deref()
                    .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
                    .is_some_and(|d| d >= today)
            }) {
                let is_next =
                    current_event_short.is_none_or(|cur| !cur.eq_ignore_ascii_case(&ev.short_name));
                return (
                    active_slot,
                    Some(UpcomingSchedule {
                        is_next_event: is_next,
                        event_name: ev.name,
                        event_short_name: Some(ev.short_name),
                        country_iso: ev.country_iso,
                        flag_emoji: ev.flag_emoji,
                        circuit_name: (!ev.circuit_name.is_empty()).then_some(ev.circuit_name),
                        event_categories: ev.categories,
                        category_name: None,
                        session_label: None,
                        start_iso: ev.date_start,
                        end_iso: ev.date_end,
                    }),
                    circuit_specs,
                );
            }
        }

        (active_slot, None, circuit_specs)
    }

    async fn fetch_world_standings_dto(
        &self,
        season: &Season,
        category: &Category,
        kind: WorldStandingKind,
    ) -> CoreResult<(WorldStandingsResponseDto, bool)> {
        let key = format!(
            "results:v2:world-standings:{}:{}:{}",
            season.id,
            category.id,
            kind.as_query_str()
        );
        let ttl = season_ttl(season);
        match self
            .cached_fetch(&key, ttl, || {
                self.client.world_standings(&season.id, &category.id, kind)
            })
            .await
        {
            Ok(dto) => Ok((dto, false)),
            Err(CoreError::Api(ApiError::NotFound { .. })) => {
                Ok((WorldStandingsResponseDto::default(), false))
            }
            Err(CoreError::Api(ApiError::UnexpectedStatus { status: 424, .. })) => {
                Ok((WorldStandingsResponseDto::default(), true))
            }
            Err(err) => Err(err),
        }
    }

    async fn load_color_palette(&self, season: &Season, category: &Category) -> ColorPaletteIndex {
        let mut palette = ColorPaletteIndex::default();
        let ttl = season_ttl(season);

        if let Some(broadcast_cat_id) = broadcast_teams_category_uuid(category) {
            let key = format!("broadcast:teams:{}:{}", broadcast_cat_id, season.year);
            if let Ok(teams) = self
                .cached_fetch(&key, ttl, || {
                    self.client.broadcast_teams(&broadcast_cat_id, season.year)
                })
                .await
            {
                palette.ingest_teams(&teams);
            }
        }

        let riders_key = format!("broadcast:riders:{}", season.year);
        if let Ok(riders) = self
            .cached_fetch(&riders_key, ttl, || {
                self.client.broadcast_riders(season.year)
            })
            .await
        {
            palette.ingest_riders(&riders);
        }

        palette
    }

    async fn load_event_broadcast_enrichment(
        &self,
        event: &EventSummary,
        ttl: Duration,
    ) -> BroadcastEventEnrichment {
        let Some(broadcast_id) = event.broadcast_id.as_ref() else {
            return BroadcastEventEnrichment::default();
        };
        let key = format!("broadcast:event:{broadcast_id}");
        let Ok(detail) = self
            .cached_fetch::<BroadcastEventDto, _, _>(&key, ttl, || {
                self.client.broadcast_event(broadcast_id)
            })
            .await
        else {
            return BroadcastEventEnrichment::default();
        };

        let flag_image_url = detail
            .assets
            .iter()
            .find(|a| a.kind.as_deref() == Some("FLAG"))
            .and_then(|a| a.path.clone());
        let circuit_image_url = detail.circuit.as_ref().and_then(|c| {
            c.tracks
                .iter()
                .find(|t| t.is_active == Some(true))
                .or_else(|| c.tracks.first())
                .and_then(|t| {
                    t.assets
                        .get("info")
                        .and_then(|opt| opt.as_ref())
                        .or_else(|| t.assets.get("simple").and_then(|opt| opt.as_ref()))
                        .and_then(|a| a.path.clone())
                })
        });
        let circuit_specs = extract_circuit_specs(&detail);

        BroadcastEventEnrichment {
            flag_image_url,
            circuit_image_url,
            circuit_specs,
            broadcasts: detail.broadcasts,
        }
    }

    async fn cached_fetch<T, F, Fut>(&self, key: &str, ttl: Duration, fetch: F) -> CoreResult<T>
    where
        T: Serialize + DeserializeOwned,
        F: FnOnce() -> Fut,
        Fut: Future<Output = gpterm_api::ApiResult<T>>,
    {
        let started = Instant::now();
        let endpoint = endpoint_for_cache_key(key);

        if let Some(cached) = self.cache.read_json::<T>(key, ttl, self.policy)? {
            self.tracer.record(RequestTrace::new(
                endpoint,
                RequestSource::CacheHit,
                "CACHE",
                started.elapsed(),
                None,
            ));
            return Ok(cached);
        }

        if self.policy == CachePolicy::OfflineOnly {
            self.tracer.record(RequestTrace::new(
                endpoint,
                RequestSource::Error,
                "OFFLINE",
                started.elapsed(),
                None,
            ));
            return Err(CoreError::OfflineCacheMiss {
                key: key.to_owned(),
            });
        }

        match fetch().await {
            Ok(data) => {
                if let Err(err) = self.cache.write_json(key, &data) {
                    debug!(key, error = %err, "failed to update disk cache; returning fresh data");
                }
                self.tracer.record(RequestTrace::new(
                    endpoint,
                    RequestSource::HttpOk,
                    "HTTP 200",
                    started.elapsed(),
                    None,
                ));
                Ok(data)
            }
            Err(api_err) => {
                let status_lbl = format_api_error_status(&api_err);
                if self.policy != CachePolicy::ForceRefresh
                    && let Some(stale) = self.cache.read_stale_json::<T>(key)
                {
                    debug!(key, error = %api_err, "serving stale cached payload after API error");
                    self.tracer.record(RequestTrace::new(
                        endpoint,
                        RequestSource::StaleFallback,
                        "STALE",
                        started.elapsed(),
                        Some(status_lbl),
                    ));
                    return Ok(stale);
                }
                self.tracer.record(RequestTrace::new(
                    endpoint,
                    RequestSource::Error,
                    status_lbl,
                    started.elapsed(),
                    None,
                ));
                Err(CoreError::Api(api_err))
            }
        }
    }
}

fn endpoint_for_cache_key(key: &str) -> String {
    let parts: Vec<&str> = key.split(':').collect();
    match parts.as_slice() {
        ["results", "seasons"] => "/motogp/v1/results/seasons".to_owned(),
        ["results", "categories", season] => {
            format!("/motogp/v1/results/categories?seasonUuid={season}")
        }
        ["results", "events", season] => format!("/motogp/v1/results/events?seasonUuid={season}"),
        ["results", "sessions", ev, cat] => {
            format!("/motogp/v1/results/sessions?eventUuid={ev}&categoryUuid={cat}")
        }
        ["results", "grid", ev, cat] => {
            format!("/motogp/v1/results/event/{ev}/category/{cat}/grid")
        }
        ["results", "classification", sess, is_test] => {
            format!("/motogp/v1/results/session/{sess}/classification?test={is_test}")
        }
        ["results", "v2", "world-standings", season, cat, kind] => {
            format!("/motogp/v2/results/world-standings?category={cat}&season={season}&type={kind}")
        }
        ["results", "standings", "bmwaward", season] => {
            format!("/motogp/v1/results/standings/bmwaward?seasonUuid={season}")
        }
        ["results", "standings", season, cat] => {
            format!("/motogp/v1/results/standings?seasonUuid={season}&categoryUuid={cat}")
        }
        ["broadcast", "events", year] => format!("/motogp/v1/events?seasonYear={year}"),
        ["broadcast", "event", id] => format!("/motogp/v1/events/{id}"),
        ["broadcast", "riders", year] => format!("/motogp/v1/riders?seasonYear={year}"),
        ["broadcast", "teams", cat, year] => {
            format!("/motogp/v1/teams?categoryUuid={cat}&seasonYear={year}")
        }
        _ => key.to_owned(),
    }
}

fn map_live_rider_rows(
    feed: &gpterm_api::models::live_timing::LiveTimingFeedDto,
) -> Vec<LiveRiderRow> {
    feed.ordered_riders()
        .into_iter()
        .map(|r| {
            let name = format!(
                "{} {}",
                r.rider_name.as_deref().unwrap_or_default().trim(),
                r.rider_surname.as_deref().unwrap_or_default().trim()
            )
            .trim()
            .to_owned();
            let flag_emoji = r.rider_nation.as_deref().and_then(flag_emoji_from_iso);
            let color =
                OfficialColorPair::from_api_hex(r.color.as_deref(), r.text_color.as_deref());
            LiveRiderRow {
                position: r.pos,
                rider_number: r.rider_number.clone().unwrap_or_default(),
                rider_name: if name.is_empty() {
                    r.rider_shortname.clone().unwrap_or_default()
                } else {
                    name
                },
                nation: r.rider_nation.clone(),
                flag_emoji,
                team_name: r.team_name.clone(),
                bike_name: r.bike_name.clone(),
                best_lap: r.lap_time.clone(),
                best_lap_num: r.num_lap.filter(|&n| n > 0),
                last_lap: r.last_lap_time.clone(),
                laps: r.last_lap.or(r.num_lap),
                gap_first: r.gap_first.clone(),
                gap_prev: r.gap_prev.clone(),
                status: r.status_name.clone(),
                track_status: r
                    .trac_status
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
                on_pit: r.on_pit,
                color,
            }
        })
        .collect()
}

fn format_api_error_status(err: &ApiError) -> String {
    match err {
        ApiError::NotFound { .. } => "HTTP 404".to_owned(),
        ApiError::RateLimited { .. } => "HTTP 429".to_owned(),
        ApiError::ServerError { status, .. } | ApiError::UnexpectedStatus { status, .. } => {
            format!("HTTP {status}")
        }
        ApiError::Deserialization { .. } => "DECODE ERR".to_owned(),
        ApiError::Transport { .. } => "NET ERR".to_owned(),
        ApiError::InvalidUrl { .. } => "URL ERR".to_owned(),
        ApiError::ClientBuild(_) => "CLIENT ERR".to_owned(),
    }
}

const fn season_ttl(season: &Season) -> Duration {
    if season.is_current {
        CURRENT_SEASON_TTL
    } else {
        HISTORICAL_TTL
    }
}

fn normalize_category_slug(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn normalize_lookup_key(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn map_event_summary(dto: ResultsEventDto) -> EventSummary {
    let country_iso = dto.country.as_ref().and_then(|c| c.iso.clone());
    let flag_emoji = country_iso.as_deref().and_then(flag_emoji_from_iso);
    let name = dto
        .sponsored_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(dto.name);
    EventSummary {
        id: dto.id,
        broadcast_id: dto.toad_api_uuid,
        short_name: dto.short_name.unwrap_or_default(),
        name,
        circuit_name: dto.circuit.and_then(|c| c.name).unwrap_or_default(),
        country_name: dto.country.and_then(|c| c.name).unwrap_or_default(),
        country_iso,
        flag_emoji,
        date_start: dto.date_start,
        date_end: dto.date_end,
        is_test: dto.test,
        status: dto.status,
        categories: Vec::new(),
    }
}

fn enrich_event_categories(events: &mut [EventSummary], bc_events: &[BroadcastEventDto]) {
    for ev in events {
        let matched = bc_events.iter().find(|bc| {
            let id_match = ev
                .broadcast_id
                .as_ref()
                .is_some_and(|bid| bc.id.as_ref().is_some_and(|bc_id| bc_id == bid));
            let code_match = bc
                .shortname
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(&ev.short_name));
            id_match || code_match
        });
        if let Some(bc) = matched {
            ev.categories = extract_broadcast_categories(bc);
        }
    }
}

fn extract_broadcast_categories(ev: &BroadcastEventDto) -> Vec<String> {
    let mut names = Vec::new();
    for cat in &ev.categories {
        if let Some(name) = cat.name.as_deref().map(str::trim).filter(|n| !n.is_empty())
            && !names
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(name))
        {
            names.push(name.to_owned());
        }
    }
    names
}

fn map_session_weather(condition: Option<&SessionConditionDto>) -> Option<TrackWeather> {
    let cond = condition?;
    let clean_text = |opt: Option<&str>| {
        opt.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    };
    let clean_metric = |opt: Option<&str>| {
        opt.map(str::trim)
            .filter(|s| s.chars().any(|c| c.is_ascii_digit()))
            .map(|s| s.replace('º', "°"))
    };
    let parsed = TrackWeather {
        track: clean_text(cond.track.as_deref()),
        weather: clean_text(cond.weather.as_deref()),
        air_temp: clean_metric(cond.air.as_deref()),
        ground_temp: clean_metric(cond.ground.as_deref()),
        humidity: clean_metric(cond.humidity.as_deref()),
    };
    if parsed.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

fn map_session_summary(dto: &ResultsSessionDto, format: WeekendFormat) -> SessionSummary {
    let kind = dto.kind();
    let weather = map_session_weather(dto.condition.as_ref());
    let conditions = weather.as_ref().map(TrackWeather::compact_summary);

    SessionSummary {
        id: dto.id.clone(),
        short_label: dto.short_label(),
        raw_type: dto.session_type.clone(),
        number: dto.number,
        qualifying_cutoff: format.qualifying_cutoff(&kind, dto.number),
        grid_target: format.grid_target(&kind),
        kind,
        status: dto.status.clone(),
        date: dto.date.clone(),
        broadcast_start_iso: None,
        conditions,
        weather,
    }
}

#[derive(Debug, Default)]
struct BroadcastEventEnrichment {
    flag_image_url: Option<String>,
    circuit_image_url: Option<String>,
    circuit_specs: Option<CircuitSpecs>,
    broadcasts: Vec<EventBroadcastSlotDto>,
}

fn enrich_session_broadcast_times(
    sessions: &mut [SessionSummary],
    slots: &[EventBroadcastSlotDto],
    category: &Category,
) {
    if slots.is_empty() {
        return;
    }
    let cat_slug = normalize_category_slug(&category.name);
    for session in sessions {
        let target = normalize_session_code(&session.short_label);
        let matched = slots.iter().find(|slot| {
            let is_sport = slot
                .slot_type
                .as_deref()
                .is_none_or(|t| t.eq_ignore_ascii_case("SPORT"));
            let is_not_media = !slot
                .kind
                .as_deref()
                .is_some_and(|k| k.eq_ignore_ascii_case("PRESS"));
            if !is_sport || !is_not_media || slot.date_start.is_none() {
                return false;
            }
            let cat_ok = slot.category.as_ref().is_some_and(|c| {
                let id_match = category
                    .legacy_id
                    .is_some_and(|lid| c.timing_id == Some(lid) || c.legacy_id == Some(lid));
                let name_match = c
                    .name
                    .as_deref()
                    .is_some_and(|n| normalize_category_slug(n) == cat_slug);
                id_match || name_match
            });
            let code_ok = slot
                .shortname
                .as_deref()
                .is_some_and(|s| normalize_session_code(s) == target);
            cat_ok && code_ok
        });
        if let Some(slot) = matched {
            session.broadcast_start_iso.clone_from(&slot.date_start);
        }
    }
}

fn normalize_session_code(raw: &str) -> String {
    match normalize_lookup_key(raw).as_str() {
        "race" | "rac" => "rac".to_owned(),
        "sprint" | "spr" => "spr".to_owned(),
        "wup" | "wu" | "warmup" => "wup".to_owned(),
        other => other.to_owned(),
    }
}

fn map_grid_entry(dto: &GridPositionDto, palette: &ColorPaletteIndex) -> GridEntry {
    let iso = dto.rider.country.as_ref().and_then(|c| c.iso.clone());
    let flag_emoji = iso.as_deref().and_then(flag_emoji_from_iso);
    let color = palette.lookup_rider_or_team(
        dto.rider
            .riders_api_uuid
            .as_ref()
            .map(gpterm_api::RiderUuid::as_str),
        None,
        dto.team_name.as_deref(),
        None,
    );
    GridEntry {
        position: dto.qualifying_position.unwrap_or(0),
        rider_name: dto.rider.full_name.clone().unwrap_or_default(),
        country_iso: iso,
        flag_emoji,
        team_name: dto.team_name.clone(),
        qualifying_time: dto.qualifying_time.clone(),
        color,
    }
}

/// Extracts official circuit technical specifications from a Broadcast event payload.
///
/// Prefers the active track layout (`is_active == Some(true)`), falling back to the first track.
/// Returns `None` when no numeric track specifications are available.
pub fn extract_circuit_specs(ev: &BroadcastEventDto) -> Option<CircuitSpecs> {
    let circuit = ev.circuit.as_ref()?;
    let track = circuit
        .tracks
        .iter()
        .find(|t| t.is_active == Some(true))
        .or_else(|| circuit.tracks.first());

    let round_positive_meters = |val: f64| -> Option<u32> {
        if !val.is_finite() || val <= 0.0 || val > f64::from(u32::MAX) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(val.round() as u32)
    };
    let parse_meters_str = |opt: Option<&str>| -> Option<u32> {
        opt.and_then(|s| s.trim().parse::<f64>().ok())
            .and_then(round_positive_meters)
    };
    let parse_corners = |opt: Option<&str>| -> Option<u8> {
        opt.and_then(|s| s.trim().parse::<u8>().ok())
            .filter(|&v| v > 0)
    };
    let units_meters = |units: Option<&gpterm_api::models::common::MeasurementUnitsDto>| {
        units
            .and_then(|u| u.meters.or_else(|| u.kilometers.map(|km| km * 1_000.0)))
            .and_then(round_positive_meters)
    };

    let specs = CircuitSpecs {
        length_m: track.and_then(|t| {
            units_meters(t.length_units.as_ref()).or_else(|| parse_meters_str(t.length.as_deref()))
        }),
        width_m: track.and_then(|t| {
            units_meters(t.width_units.as_ref()).or_else(|| parse_meters_str(t.width.as_deref()))
        }),
        longest_straight_m: track.and_then(|t| {
            units_meters(t.longest_straight_units.as_ref())
                .or_else(|| parse_meters_str(t.longest_straight.as_deref()))
        }),
        left_corners: track.and_then(|t| parse_corners(t.left_corners.as_deref())),
        right_corners: track.and_then(|t| parse_corners(t.right_corners.as_deref())),
        constructed: circuit.constructed,
    };

    if specs.is_empty() { None } else { Some(specs) }
}

fn find_circuit_specs_for_live(
    events: &[BroadcastEventDto],
    current_event_short: Option<&str>,
    current_circuit_name: &str,
) -> Option<CircuitSpecs> {
    let circuit_key = normalize_lookup_key(current_circuit_name);
    if !circuit_key.is_empty()
        && let Some(specs) = events
            .iter()
            .filter(|ev| {
                ev.circuit
                    .as_ref()
                    .and_then(|c| c.name.as_deref())
                    .is_some_and(|n| normalize_lookup_key(n) == circuit_key)
            })
            .find_map(extract_circuit_specs)
    {
        return Some(specs);
    }

    let short = current_event_short?.trim();
    if short.is_empty() {
        return None;
    }
    events
        .iter()
        .filter(|ev| {
            ev.shortname
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(short))
        })
        .find_map(extract_circuit_specs)
}

/// Selects the most relevant default event from a season calendar for a given reference date:
/// 1. Any event currently marked `LIVE` or `CURRENT` (most recent if multiple).
/// 2. Otherwise the latest finished or already-started event (`status == "FINISHED"` or `date_start <= today`).
/// 3. Otherwise (upcoming season with nothing started yet) the earliest upcoming event.
pub fn select_latest_event(events: &[EventSummary], today: NaiveDate) -> Option<&EventSummary> {
    if events.is_empty() {
        return None;
    }

    let parse_date = |raw: Option<&str>| -> Option<NaiveDate> {
        raw.and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
    };

    let is_live = |ev: &EventSummary| {
        ev.status
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("LIVE") || s.eq_ignore_ascii_case("CURRENT"))
    };

    if let Some(live) = events
        .iter()
        .filter(|ev| is_live(ev))
        .max_by_key(|ev| (parse_date(ev.date_start.as_deref()), !ev.is_test))
    {
        return Some(live);
    }

    let is_started_or_finished = |ev: &EventSummary| {
        ev.status
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case("FINISHED"))
            || parse_date(ev.date_start.as_deref()).is_some_and(|start| start <= today)
    };

    if let Some(latest_past) = events
        .iter()
        .filter(|ev| is_started_or_finished(ev))
        .max_by_key(|ev| {
            (
                parse_date(ev.date_end.as_deref()).or_else(|| parse_date(ev.date_start.as_deref())),
                parse_date(ev.date_start.as_deref()),
                !ev.is_test,
            )
        })
    {
        return Some(latest_past);
    }

    events.iter().min_by_key(|ev| {
        (
            parse_date(ev.date_start.as_deref()).unwrap_or(NaiveDate::MAX),
            ev.is_test,
        )
    })
}

fn resolve_event(
    events: &[EventSummary],
    query: Option<&str>,
    today: NaiveDate,
) -> CoreResult<EventSummary> {
    match query.map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => match_event(events, q),
        None => select_latest_event(events, today)
            .cloned()
            .ok_or_else(|| CoreError::EventNotFound("latest".to_owned())),
    }
}

fn match_event(events: &[EventSummary], query: &str) -> CoreResult<EventSummary> {
    let needle = query.trim().to_ascii_lowercase();
    if let Some(exact) = events
        .iter()
        .find(|e| e.short_name.to_ascii_lowercase() == needle || e.id.as_str() == query)
    {
        return Ok(exact.clone());
    }
    if let Some(partial) = events.iter().find(|e| {
        e.name.to_ascii_lowercase().contains(&needle)
            || e.country_name.to_ascii_lowercase().contains(&needle)
            || e.circuit_name.to_ascii_lowercase().contains(&needle)
    }) {
        return Ok(partial.clone());
    }
    Err(CoreError::EventNotFound(query.to_owned()))
}

fn match_session(sessions: &[ResultsSessionDto], query: &str) -> CoreResult<ResultsSessionDto> {
    let needle = query.trim().to_ascii_uppercase();
    if let Some(found) = sessions.iter().find(|s| {
        s.short_label().to_ascii_uppercase() == needle
            || s.session_type.to_ascii_uppercase() == needle
            || s.id.as_str() == query
    }) {
        return Ok(found.clone());
    }
    Err(CoreError::SessionNotFound(query.to_owned()))
}

fn rank_group_rows(mut rows: Vec<GroupStandingRow>) -> Vec<GroupStandingRow> {
    rows.sort_by(|a, b| {
        b.points
            .total_cmp(&a.points)
            .then_with(|| b.race_wins.cmp(&a.race_wins))
            .then_with(|| b.sprint_wins.cmp(&a.sprint_wins))
            .then_with(|| a.name.cmp(&b.name))
    });
    for (idx, row) in rows.iter_mut().enumerate() {
        row.position = u32::try_from(idx + 1).unwrap_or(u32::MAX);
    }
    rows
}

/// Returns `true` when `legacy_id` corresponds to the premier MotoGP class (`3`).
pub const fn is_premier_class(legacy_id: Option<u32>) -> bool {
    matches!(legacy_id, Some(3))
}

/// Selects the next upcoming track session (across all championship categories) or the next
/// upcoming event from a list of Broadcast events relative to `now`.
pub fn select_next_upcoming_from_broadcast_events(
    events: &[BroadcastEventDto],
    current_event_short: Option<&str>,
    now: DateTime<Utc>,
) -> Option<UpcomingSchedule> {
    let mut best_slot: Option<(DateTime<Utc>, &BroadcastEventDto, &EventBroadcastSlotDto)> = None;

    for ev in events {
        if let Some(slot) = earliest_future_sport_slot(&ev.broadcasts, now)
            && let Some(start) = slot.date_start.as_deref().and_then(parse_broadcast_ts)
            && best_slot
                .as_ref()
                .is_none_or(|(best_dt, _, _)| start < *best_dt)
        {
            best_slot = Some((start, ev, slot));
        }
    }

    if let Some((_, ev, slot)) = best_slot {
        return Some(build_upcoming_from_broadcast(
            ev,
            Some(slot),
            current_event_short,
        ));
    }

    // No individual SPORT slot timestamps found; pick the earliest future event by `date_start`.
    let mut best_event: Option<(DateTime<Utc>, &BroadcastEventDto)> = None;
    for ev in events {
        let Some(start) = ev.date_start.as_deref().and_then(parse_broadcast_ts) else {
            continue;
        };
        if start > now
            && best_event
                .as_ref()
                .is_none_or(|(best_dt, _)| start < *best_dt)
        {
            best_event = Some((start, ev));
        }
    }

    best_event.map(|(_, ev)| build_upcoming_from_broadcast(ev, None, current_event_short))
}

fn build_upcoming_from_broadcast(
    ev: &BroadcastEventDto,
    slot: Option<&EventBroadcastSlotDto>,
    current_event_short: Option<&str>,
) -> UpcomingSchedule {
    let country_iso = ev
        .country
        .clone()
        .or_else(|| ev.circuit.as_ref().and_then(|c| c.iso_code.clone()));
    let flag_emoji = country_iso.as_deref().and_then(flag_emoji_from_iso);
    let circuit_name = ev
        .circuit
        .as_ref()
        .and_then(|c| c.name.clone())
        .filter(|n| !n.trim().is_empty());
    UpcomingSchedule {
        is_next_event: is_different_event(current_event_short, ev.shortname.as_deref()),
        event_name: ev
            .name
            .clone()
            .or_else(|| ev.additional_name.clone())
            .unwrap_or_default(),
        event_short_name: ev.shortname.clone(),
        country_iso,
        flag_emoji,
        circuit_name,
        event_categories: extract_broadcast_categories(ev),
        category_name: slot.and_then(|s| s.category.as_ref().and_then(|c| c.name.clone())),
        session_label: slot.and_then(|s| s.shortname.clone().or_else(|| s.name.clone())),
        start_iso: slot
            .and_then(|s| s.date_start.clone())
            .or_else(|| ev.date_start.clone()),
        end_iso: slot
            .and_then(|s| s.date_end.clone())
            .or_else(|| ev.date_end.clone()),
    }
}

/// Selects the currently active `SPORT` broadcast slot (across all categories) whose live wake-up
/// window `[start - 2 minutes, end + 15 minutes]` contains `now`.
///
/// When two adjacent sessions' windows overlap (e.g., the `+15m` tail of a finished Moto3 session
/// overlapping the `-2m` wake-up lead of an upcoming Moto2 session), returns the slot with the
/// **latest** start timestamp so the imminent/starting session always takes precedence.
#[must_use]
pub fn select_active_sport_slot_from_broadcast_events(
    events: &[BroadcastEventDto],
    current_event_short: Option<&str>,
    now: DateTime<Utc>,
) -> Option<UpcomingSchedule> {
    let mut best: Option<(DateTime<Utc>, UpcomingSchedule)> = None;

    for ev in events {
        for slot in ev.broadcasts.iter().filter(|s| is_sport_broadcast_slot(s)) {
            let Some(start) = slot.date_start.as_deref().and_then(parse_broadcast_ts) else {
                continue;
            };
            let candidate = build_upcoming_from_broadcast(ev, Some(slot), current_event_short);
            if candidate.is_in_live_window(now)
                && best
                    .as_ref()
                    .is_none_or(|(best_start, _)| start > *best_start)
            {
                best = Some((start, candidate));
            }
        }
    }

    best.map(|(_, slot)| slot)
}

fn is_sport_broadcast_slot(slot: &EventBroadcastSlotDto) -> bool {
    let is_sport = slot
        .slot_type
        .as_deref()
        .is_none_or(|t| t.eq_ignore_ascii_case("SPORT"));
    let is_not_media = !slot
        .kind
        .as_deref()
        .is_some_and(|k| k.eq_ignore_ascii_case("PRESS"));
    is_sport && is_not_media
}

fn earliest_future_sport_slot(
    slots: &[EventBroadcastSlotDto],
    now: DateTime<Utc>,
) -> Option<&EventBroadcastSlotDto> {
    slots
        .iter()
        .filter(|s| is_sport_broadcast_slot(s))
        .filter_map(|s| {
            let start = s.date_start.as_deref().and_then(parse_broadcast_ts)?;
            if start > now { Some((start, s)) } else { None }
        })
        .min_by_key(|(start, _)| *start)
        .map(|(_, slot)| slot)
}

fn parse_broadcast_ts(raw: &str) -> Option<DateTime<Utc>> {
    let trimmed = raw.trim();
    if let Some(dt) = parse_iso_fixed_offset(trimmed) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        let naive = date.and_hms_opt(0, 0, 0)?;
        return Some(Utc.from_utc_datetime(&naive));
    }
    None
}

fn is_different_event(current_short: Option<&str>, candidate_short: Option<&str>) -> bool {
    match (current_short, candidate_short) {
        (Some(cur), Some(cand)) => !cur.trim().eq_ignore_ascii_case(cand.trim()),
        _ => true,
    }
}

fn append_team_riders(
    team_dtos: Vec<BroadcastTeamDto>,
    fallback_category: &str,
    season_year: SeasonYear,
    seen_keys: &mut std::collections::HashSet<String>,
    profiles: &mut Vec<RiderProfile>,
) {
    for team_dto in team_dtos {
        let team_color = OfficialColorPair::from_api_hex(
            team_dto.color.as_deref(),
            team_dto.text_color.as_deref(),
        );
        let team_name = team_dto.name.clone();
        let team_ctor = team_dto.constructor.as_ref().and_then(|c| c.name.clone());
        let team_cat = team_dto
            .category
            .as_ref()
            .and_then(|c| c.name.clone())
            .or_else(|| Some(fallback_category.to_owned()));

        for rider_dto in team_dto.riders {
            let full_name = format!(
                "{} {}",
                rider_dto.name.as_deref().unwrap_or_default().trim(),
                rider_dto.surname.as_deref().unwrap_or_default().trim()
            )
            .trim()
            .to_owned();
            if full_name.is_empty() {
                continue;
            }
            let dedup_key = rider_dto.legacy_id.map_or_else(
                || normalize_lookup_key(&full_name),
                |lid| format!("lid:{lid}"),
            );
            if !seen_keys.insert(dedup_key) {
                continue;
            }
            let step = rider_dto
                .career
                .iter()
                .find(|c| c.season == Some(season_year.value()))
                .or(rider_dto.current_career_step.as_ref());
            let iso = rider_dto.country.as_ref().and_then(|c| c.iso.clone());
            let flag_emoji = iso.as_deref().and_then(flag_emoji_from_iso);
            let flag_url = rider_dto.country.as_ref().and_then(|c| c.flag.clone());
            let portrait_url = step.and_then(|s| s.pictures.as_ref()).and_then(|p| {
                p.portrait
                    .clone()
                    .or_else(|| p.profile.as_ref().and_then(|pr| pr.main.clone()))
            });

            profiles.push(RiderProfile {
                id: rider_dto.id,
                legacy_id: rider_dto.legacy_id,
                full_name,
                number: step.and_then(|s| s.number),
                country_iso: iso,
                flag_emoji,
                flag_url,
                category_name: team_cat.clone(),
                team_name: team_name.clone(),
                constructor_name: team_ctor.clone(),
                color: team_color,
                portrait_url,
            });
        }
    }
}

fn map_broadcast_riders_fallback(
    dtos: Vec<gpterm_api::models::broadcast::BroadcastRiderDto>,
    category_query: Option<&str>,
) -> Vec<RiderProfile> {
    let filter = category_query.map(normalize_category_slug);
    dtos.into_iter()
        .filter_map(|dto| {
            let step = dto.current_career_step.as_ref();
            let cat_name = step
                .and_then(|s| s.category.as_ref())
                .and_then(|c| c.name.clone());
            if let Some(target) = filter.as_deref() {
                let actual = cat_name.as_deref().map(normalize_category_slug)?;
                if actual != target && !actual.contains(target) {
                    return None;
                }
            }
            let full_name = format!(
                "{} {}",
                dto.name.as_deref().unwrap_or_default().trim(),
                dto.surname.as_deref().unwrap_or_default().trim()
            )
            .trim()
            .to_owned();
            let iso = dto.country.as_ref().and_then(|c| c.iso.clone());
            let flag_emoji = iso.as_deref().and_then(flag_emoji_from_iso);
            let flag_url = dto.country.as_ref().and_then(|c| c.flag.clone());
            let team = step.and_then(|s| s.team.as_ref());
            let color = team.and_then(|t| {
                OfficialColorPair::from_api_hex(t.color.as_deref(), t.text_color.as_deref())
            });
            let portrait_url = step.and_then(|s| s.pictures.as_ref()).and_then(|p| {
                p.portrait
                    .clone()
                    .or_else(|| p.profile.as_ref().and_then(|pr| pr.main.clone()))
            });

            Some(RiderProfile {
                id: dto.id,
                legacy_id: dto.legacy_id,
                full_name,
                number: step.and_then(|s| s.number),
                country_iso: iso,
                flag_emoji,
                flag_url,
                category_name: cat_name,
                team_name: team
                    .and_then(|t| t.name.clone())
                    .or_else(|| step.and_then(|s| s.sponsored_team.clone())),
                constructor_name: team
                    .and_then(|t| t.constructor.as_ref())
                    .and_then(|c| c.name.clone()),
                color,
                portrait_url,
            })
        })
        .collect()
}

fn team_identity_tokens(raw: &str) -> Vec<String> {
    const GENERIC: &[&str] = &[
        "team",
        "racing",
        "motogp",
        "moto2",
        "moto3",
        "motoe",
        "factory",
        "official",
        "motorsport",
        "squadra",
        "corse",
    ];
    raw.split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
        .filter(|tok| tok.len() >= 3 && !GENERIC.contains(&tok.as_str()))
        .collect()
}

/// Identifies canonical MotoGP team franchises whose title sponsor or factory name changed
/// across seasons without sharing a `legacy_id` in Pulselive (e.g., `Repsol Honda Team` ↔
/// `Honda HRC Castrol` ↔ `Honda HRC`, never colliding with `LCR Honda`).
fn canonical_team_franchise(raw: &str) -> Option<&'static str> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("vr46") {
        return Some("vr46");
    }
    if lower.contains("pramac") {
        return Some("pramac");
    }
    if lower.contains("gresini") {
        return Some("gresini");
    }
    if lower.contains("tech3") || lower.contains("tech 3") {
        return Some("tech3");
    }
    if lower.contains("trackhouse") {
        return Some("trackhouse");
    }
    if lower.contains("lcr") {
        return Some("lcr");
    }
    if lower.contains("honda")
        && (lower.contains("repsol") || lower.contains("hrc") || lower.contains("castrol"))
    {
        return Some("factory_honda");
    }
    None
}

fn find_matching_team_row<'a>(
    rows: &'a [GroupStandingRow],
    team_name: &str,
) -> Option<&'a GroupStandingRow> {
    let target = team_name.trim();
    if target.is_empty() {
        return None;
    }

    // 1. Exact case-insensitive match
    if let Some(row) = rows
        .iter()
        .find(|r| r.name.trim().eq_ignore_ascii_case(target))
    {
        return Some(row);
    }

    // 2. Substring match on normalized alphanumeric forms
    let target_norm = normalize_category_slug(target);
    if !target_norm.is_empty()
        && let Some(row) = rows.iter().find(|r| {
            let cand = normalize_category_slug(&r.name);
            cand == target_norm || cand.contains(&target_norm) || target_norm.contains(&cand)
        })
    {
        return Some(row);
    }

    // 3. Canonical franchise match (handles Repsol Honda <-> Honda HRC, VR46, Tech3, Pramac, etc.)
    if let Some(franchise) = canonical_team_franchise(target)
        && let Some(row) = rows
            .iter()
            .find(|r| canonical_team_franchise(&r.name) == Some(franchise))
    {
        return Some(row);
    }

    // 4. Sponsor-resilient distinctive token overlap
    let target_tokens = team_identity_tokens(target);
    if target_tokens.is_empty() {
        return None;
    }
    rows.iter()
        .filter_map(|row| {
            let cand_tokens = team_identity_tokens(&row.name);
            let shared = target_tokens
                .iter()
                .filter(|t| cand_tokens.contains(t))
                .count();
            let strong = shared >= 2
                || (shared == 1 && (target_tokens.len() == 1 || cand_tokens.len() == 1));
            strong.then_some((shared, row))
        })
        .max_by_key(|(shared, _)| *shared)
        .map(|(_, row)| row)
}
