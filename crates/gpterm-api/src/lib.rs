//! Async HTTP client and defensive DTO models for the MotoGP Pulselive API.
//!
//! This crate isolates all HTTP transport details (`reqwest` with `rustls`) and
//! volatile JSON schemas from `https://api.motogp.pulselive.com/motogp/v1`.

/// Default base URL for the public MotoGP Pulselive v1 API.
pub const DEFAULT_BASE_URL: &str = "https://api.motogp.pulselive.com/motogp/v1";

#[cfg(test)]
mod tests {
    use super::DEFAULT_BASE_URL;

    #[test]
    fn default_base_url_uses_https_pulselive_endpoint() {
        assert!(DEFAULT_BASE_URL.starts_with("https://api.motogp.pulselive.com/"));
    }
}
