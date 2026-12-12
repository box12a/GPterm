//! Error types returned by [`crate::MotoGpHttpClient`] and API operations.

use std::time::Duration;

use thiserror::Error;

/// Result alias for `gpterm-api` operations.
pub type ApiResult<T> = Result<T, ApiError>;

/// Errors that can occur when communicating with the MotoGP Pulselive API.
#[derive(Debug, Error)]
pub enum ApiError {
    /// Failed to construct or configure the underlying HTTP client.
    #[error("failed to initialize HTTP client: {0}")]
    ClientBuild(#[source] reqwest::Error),

    /// Failed to parse or join a request URL.
    #[error("invalid URL '{url}': {source}")]
    InvalidUrl {
        /// The raw URL string that failed to parse.
        url: String,
        /// Underlying URL parser error.
        #[source]
        source: url::ParseError,
    },

    /// Transport-level HTTP error (connection failure, DNS, TLS, timeout).
    #[error("HTTP transport error for '{endpoint}': {source}")]
    Transport {
        /// Endpoint path or URL that failed.
        endpoint: String,
        /// Underlying `reqwest` transport error.
        #[source]
        source: reqwest::Error,
    },

    /// Resource was not found (HTTP 404).
    #[error("resource not found at '{endpoint}'")]
    NotFound {
        /// Endpoint path or URL returning 404.
        endpoint: String,
    },

    /// API rejected the request due to rate limiting (HTTP 429) after retries were exhausted.
    #[error("rate limited at '{endpoint}'")]
    RateLimited {
        /// Endpoint path or URL returning 429.
        endpoint: String,
        /// Optional `Retry-After` hint returned by the server.
        retry_after: Option<Duration>,
    },

    /// API returned a server-side 5xx error after retries were exhausted.
    #[error("server error ({status}) at '{endpoint}'")]
    ServerError {
        /// Endpoint path or URL returning 5xx.
        endpoint: String,
        /// HTTP status code.
        status: u16,
    },

    /// API returned an unexpected non-success HTTP status (e.g., 400, 403).
    #[error("unexpected HTTP status {status} at '{endpoint}'")]
    UnexpectedStatus {
        /// Endpoint path or URL returning the unexpected status.
        endpoint: String,
        /// HTTP status code.
        status: u16,
    },

    /// Failed to deserialize the JSON response payload.
    #[error("failed to deserialize JSON from '{endpoint}': {source}")]
    Deserialization {
        /// Endpoint path or URL whose response failed to parse.
        endpoint: String,
        /// Underlying `serde_json` error.
        #[source]
        source: serde_json::Error,
    },
}

impl ApiError {
    /// Returns `true` if this error represents a transient condition that may succeed on retry.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::RateLimited { .. } | Self::ServerError { .. } => true,
            Self::Transport { source, .. } => {
                source.is_timeout()
                    || source.is_connect()
                    || source.is_request()
                    || source.is_body()
            }
            Self::ClientBuild(_)
            | Self::InvalidUrl { .. }
            | Self::NotFound { .. }
            | Self::UnexpectedStatus { .. }
            | Self::Deserialization { .. } => false,
        }
    }
}
