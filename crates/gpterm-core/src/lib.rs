//! UI-agnostic MotoGP domain engine for GPterm.
//!
//! `gpterm-core` contains domain models, weekend format detection, live timing
//! buffers, replay storage, disk caching, official visual asset normalization,
//! alerts, and i18n—with strictly zero terminal, CLI, or GUI dependencies.

/// Returns the default MotoGP Pulselive API base URL configured in `gpterm-api`.
pub fn default_api_base_url() -> &'static str {
    gpterm_api::DEFAULT_BASE_URL
}

#[cfg(test)]
mod tests {
    use super::default_api_base_url;

    #[test]
    fn exposes_api_base_url() {
        assert_eq!(default_api_base_url(), gpterm_api::DEFAULT_BASE_URL);
    }
}
