//! Async HTTP client and defensive DTO models for the MotoGP Pulselive API.
//!
//! This crate isolates all HTTP transport details (`reqwest` with pure-Rust `rustls`),
//! conditional `ETag` handling, retry backoff, binary asset downloading, and
//! volatile JSON schemas from `https://api.motogp.pulselive.com/motogp/v1`.

pub mod client;
pub mod endpoints;
pub mod error;
pub mod models;
pub mod types;

/// Default base URL for the public MotoGP Pulselive v1 API.
pub const DEFAULT_BASE_URL: &str = "https://api.motogp.pulselive.com/motogp/v1";

pub use client::{ClientConfig, DEFAULT_USER_AGENT, MotoGpClient, MotoGpHttpClient};
pub use error::{ApiError, ApiResult};
pub use types::{
    AssetPayload, CategoryUuid, CircuitUuid, ConditionalResponse, ConstructorUuid, Etag, EventUuid,
    RiderUuid, SeasonUuid, SeasonYear, SessionKind, SessionUuid, TeamUuid,
};
