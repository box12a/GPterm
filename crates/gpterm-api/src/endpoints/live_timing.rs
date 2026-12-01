//! Timing Gateway endpoints (`/timing-gateway/...`).

use crate::client::MotoGpHttpClient;
use crate::error::ApiResult;
use crate::models::live_timing::LiveTimingFeedDto;
use crate::types::{ConditionalResponse, Etag};

impl MotoGpHttpClient {
    /// Fetches the current live timing feed (`GET /timing-gateway/livetiming-lite`).
    pub async fn fetch_live_timing_lite(&self) -> ApiResult<LiveTimingFeedDto> {
        self.get_json("timing-gateway/livetiming-lite", &[]).await
    }

    /// Conditionally fetches the live timing feed using `If-None-Match`.
    pub async fn fetch_live_timing_lite_conditional(
        &self,
        if_none_match: Option<&Etag>,
    ) -> ApiResult<ConditionalResponse<LiveTimingFeedDto>> {
        self.get_json_conditional("timing-gateway/livetiming-lite", &[], if_none_match)
            .await
    }
}
