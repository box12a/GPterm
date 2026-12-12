//! Broadcast API endpoints (`/events`, `/riders`, `/teams`).

use crate::client::MotoGpHttpClient;
use crate::error::ApiResult;
use crate::models::broadcast::{
    BroadcastEventDto, BroadcastRiderDto, BroadcastTeamDto, RiderSeasonStatDto,
};
use crate::types::{CategoryUuid, EventUuid, RiderUuid, SeasonYear};

impl MotoGpHttpClient {
    /// Fetches Broadcast-enriched events for a season (`GET /events?seasonYear=...`).
    pub async fn fetch_broadcast_events(
        &self,
        season_year: SeasonYear,
    ) -> ApiResult<Vec<BroadcastEventDto>> {
        self.get_json("events", &[("seasonYear", season_year.to_string())])
            .await
    }

    /// Fetches full details, circuit tracks, assets, and weekend schedule for one event
    /// (`GET /events/{eventUuid}`).
    pub async fn fetch_broadcast_event(
        &self,
        event_uuid: &EventUuid,
    ) -> ApiResult<BroadcastEventDto> {
        let path = format!("events/{}", event_uuid.as_str());
        self.get_json(&path, &[]).await
    }

    /// Fetches Broadcast rider profiles (with flags, team hex colors, and portrait URLs)
    /// (`GET /riders?seasonYear=...`).
    pub async fn fetch_broadcast_riders(
        &self,
        season_year: SeasonYear,
    ) -> ApiResult<Vec<BroadcastRiderDto>> {
        self.get_json("riders", &[("seasonYear", season_year.to_string())])
            .await
    }

    /// Fetches a single Broadcast rider profile including full career history
    /// (`GET /riders/{riderUuid}`).
    pub async fn fetch_broadcast_rider(
        &self,
        rider_uuid: &RiderUuid,
    ) -> ApiResult<BroadcastRiderDto> {
        let path = format!("riders/{}", rider_uuid.as_str());
        self.get_json(&path, &[]).await
    }

    /// Fetches season-by-season career championship statistics across all categories
    /// (`GET /riders/{legacyId}/statistics`).
    pub async fn fetch_rider_statistics(
        &self,
        legacy_id: u64,
    ) -> ApiResult<Vec<RiderSeasonStatDto>> {
        let path = format!("riders/{legacy_id}/statistics");
        self.get_json(&path, &[]).await
    }

    /// Fetches Broadcast teams with official hex colors and rosters
    /// (`GET /teams?categoryUuid=...&seasonYear=...`).
    ///
    /// Note: `category_uuid` must be a **Broadcast API** category UUID (linkable from Results API
    /// categories via `legacy_id`, e.g., `3` for MotoGP).
    pub async fn fetch_broadcast_teams(
        &self,
        category_uuid: &CategoryUuid,
        season_year: SeasonYear,
    ) -> ApiResult<Vec<BroadcastTeamDto>> {
        self.get_json(
            "teams",
            &[
                ("categoryUuid", category_uuid.as_str().to_owned()),
                ("seasonYear", season_year.to_string()),
            ],
        )
        .await
    }
}
