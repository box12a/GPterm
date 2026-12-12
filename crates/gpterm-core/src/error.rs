//! Domain and orchestration error types for `gpterm-core`.

use std::path::PathBuf;

use thiserror::Error;

/// Result alias for `gpterm-core` operations.
pub type CoreResult<T> = Result<T, CoreError>;

/// Errors produced by `gpterm-core` services, caching, configuration, and resolution logic.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Upstream MotoGP API call failed.
    #[error("MotoGP API error: {0}")]
    Api(#[from] gpterm_api::ApiError),

    /// Requested season year could not be found in the available seasons list.
    #[error("season '{0}' not found")]
    SeasonNotFound(String),

    /// Requested championship category could not be matched.
    #[error("category '{0}' not found")]
    CategoryNotFound(String),

    /// Requested Grand Prix or test event could not be matched.
    #[error("event '{0}' not found")]
    EventNotFound(String),

    /// Requested track session could not be matched for the selected event.
    #[error("session '{0}' not found")]
    SessionNotFound(String),

    /// Operation was requested in `--offline` mode but no cached copy exists on disk.
    #[error("data for '{key}' is not available in the offline cache")]
    OfflineCacheMiss {
        /// Human-readable description of the missing cache resource.
        key: String,
    },

    /// Filesystem I/O failure while reading or writing config/cache files.
    #[error("I/O error at '{}': {source}", path.display())]
    Io {
        /// Target path that failed.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Failed to parse or serialize TOML configuration.
    #[error("configuration error: {0}")]
    Config(String),

    /// Failed to serialize or deserialize a cached JSON entry.
    #[error("cache serialization error: {0}")]
    CacheSerialization(#[from] serde_json::Error),
}
