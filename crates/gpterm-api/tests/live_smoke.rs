//! Optional live network smoke tests against `https://api.motogp.pulselive.com/motogp/v1`.
//!
//! Run manually with:
//! `cargo test -p gpterm-api --test live_smoke -- --ignored`

use gpterm_api::{MotoGpClient, MotoGpHttpClient, SeasonYear};

#[tokio::test]
#[ignore = "live MotoGP API test"]
async fn live_smoke_seasons_bmw_award_and_live_timing() {
    let client = MotoGpHttpClient::with_defaults().expect("default MotoGP HTTP client");

    let seasons = client.seasons().await.expect("live seasons");
    assert!(!seasons.is_empty());

    let season_2025 = seasons
        .iter()
        .find(|s| s.year == SeasonYear::new(2025))
        .expect("2025 season should exist");

    let bmw = client
        .bmw_award_standings(&season_2025.id)
        .await
        .expect("live BMW M Award standings");
    assert!(!bmw.classification.is_empty());

    let live = client.live_timing_lite().await.expect("live timing feed");
    assert!(live.head.category.is_some());
}
