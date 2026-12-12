//! Results API endpoints (`/results/...`).

use crate::client::MotoGpHttpClient;
use crate::error::ApiResult;
use crate::models::results::{
    BmwAwardResponseDto, GridPositionDto, ResultsCategoryDto, ResultsEventDto, ResultsSessionDto,
    SeasonDto, SessionClassificationResponseDto, StandingsResponseDto, WorldStandingKind,
    WorldStandingsResponseDto,
};
use crate::types::{CategoryUuid, ConditionalResponse, Etag, EventUuid, SeasonUuid, SessionUuid};

impl MotoGpHttpClient {
    /// Fetches all championship seasons (`GET /results/seasons`).
    pub async fn fetch_seasons(&self) -> ApiResult<Vec<SeasonDto>> {
        self.get_json("results/seasons", &[]).await
    }

    /// Conditionally fetches all championship seasons using `If-None-Match`.
    pub async fn fetch_seasons_conditional(
        &self,
        if_none_match: Option<&Etag>,
    ) -> ApiResult<ConditionalResponse<Vec<SeasonDto>>> {
        self.get_json_conditional("results/seasons", &[], if_none_match)
            .await
    }

    /// Fetches all championship categories for a season (`GET /results/categories?seasonUuid=...`).
    pub async fn fetch_categories(
        &self,
        season_uuid: &SeasonUuid,
    ) -> ApiResult<Vec<ResultsCategoryDto>> {
        self.get_json(
            "results/categories",
            &[("seasonUuid", season_uuid.as_str().to_owned())],
        )
        .await
    }

    /// Fetches events (Grands Prix and tests) for a season (`GET /results/events?seasonUuid=...`).
    pub async fn fetch_events(
        &self,
        season_uuid: &SeasonUuid,
        is_finished: Option<bool>,
    ) -> ApiResult<Vec<ResultsEventDto>> {
        let mut query = vec![("seasonUuid", season_uuid.as_str().to_owned())];
        if let Some(finished) = is_finished {
            query.push(("isFinished", finished.to_string()));
        }
        self.get_json("results/events", &query).await
    }

    /// Fetches all track sessions for an event and category (`GET /results/sessions`).
    pub async fn fetch_sessions(
        &self,
        event_uuid: &EventUuid,
        category_uuid: &CategoryUuid,
    ) -> ApiResult<Vec<ResultsSessionDto>> {
        self.get_json(
            "results/sessions",
            &[
                ("eventUuid", event_uuid.as_str().to_owned()),
                ("categoryUuid", category_uuid.as_str().to_owned()),
            ],
        )
        .await
    }

    /// Fetches full classification and circuit records for a session
    /// (`GET /results/session/{sessionUuid}/classification?test={is_test}`).
    pub async fn fetch_session_classification(
        &self,
        session_uuid: &SessionUuid,
        is_test: bool,
    ) -> ApiResult<SessionClassificationResponseDto> {
        let path = format!("results/session/{}/classification", session_uuid.as_str());
        self.get_json(&path, &[("test", is_test.to_string())]).await
    }

    /// Fetches the starting grid for an event and category
    /// (`GET /results/event/{eventUuid}/category/{categoryUuid}/grid`).
    pub async fn fetch_event_grid(
        &self,
        event_uuid: &EventUuid,
        category_uuid: &CategoryUuid,
    ) -> ApiResult<Vec<GridPositionDto>> {
        let path = format!(
            "results/event/{}/category/{}/grid",
            event_uuid.as_str(),
            category_uuid.as_str()
        );
        self.get_json(&path, &[]).await
    }

    /// Fetches official `v2` World Championship standings
    /// (`GET /motogp/v2/results/world-standings?category=...&season=...&type=...`)
    /// for Riders, Constructors, or Teams.
    pub async fn fetch_world_standings(
        &self,
        season_uuid: &SeasonUuid,
        category_uuid: &CategoryUuid,
        kind: WorldStandingKind,
    ) -> ApiResult<WorldStandingsResponseDto> {
        self.get_v2_json(
            "results/world-standings",
            &[
                ("category", category_uuid.as_str().to_owned()),
                ("season", season_uuid.as_str().to_owned()),
                ("type", kind.as_query_str().to_owned()),
            ],
        )
        .await
    }

    /// Fetches world championship rider standings via `GET /motogp/v2/results/world-standings?type=rider`
    /// (replacing deprecated `v1/results/standings` which returns HTTP 410 Gone) and adapts it
    /// into [`StandingsResponseDto`].
    pub async fn fetch_rider_standings(
        &self,
        season_uuid: &SeasonUuid,
        category_uuid: &CategoryUuid,
    ) -> ApiResult<StandingsResponseDto> {
        let v2 = self
            .fetch_world_standings(season_uuid, category_uuid, WorldStandingKind::Rider)
            .await?;
        let (file, xml_file) = v2
            .files
            .map_or((None, None), |files| (files.pdf, files.xml));
        Ok(StandingsResponseDto {
            file,
            xml_file,
            classification: v2.classification.rider,
        })
    }

    /// Fetches BMW M Award qualifying standings
    /// (`GET /results/standings/bmwaward?seasonUuid=...`).
    pub async fn fetch_bmw_award_standings(
        &self,
        season_uuid: &SeasonUuid,
    ) -> ApiResult<BmwAwardResponseDto> {
        self.get_json(
            "results/standings/bmwaward",
            &[("seasonUuid", season_uuid.as_str().to_owned())],
        )
        .await
    }

    /// Conditionally fetches BMW M Award standings using `If-None-Match`.
    pub async fn fetch_bmw_award_standings_conditional(
        &self,
        season_uuid: &SeasonUuid,
        if_none_match: Option<&Etag>,
    ) -> ApiResult<ConditionalResponse<BmwAwardResponseDto>> {
        self.get_json_conditional(
            "results/standings/bmwaward",
            &[("seasonUuid", season_uuid.as_str().to_owned())],
            if_none_match,
        )
        .await
    }
}
