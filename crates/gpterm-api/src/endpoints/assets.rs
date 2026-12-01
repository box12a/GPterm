//! Binary official visual asset downloads (country flags, circuit maps, rider portraits).

use crate::client::MotoGpHttpClient;
use crate::error::ApiResult;
use crate::types::{AssetPayload, ConditionalResponse, Etag};

impl MotoGpHttpClient {
    /// Downloads an official visual asset from its absolute URL with optional `ETag` revalidation.
    pub async fn download_asset(
        &self,
        asset_url: &str,
        if_none_match: Option<&Etag>,
    ) -> ApiResult<ConditionalResponse<AssetPayload>> {
        self.get_bytes_conditional(asset_url, if_none_match).await
    }
}
