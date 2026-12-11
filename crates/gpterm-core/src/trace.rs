//! UI-agnostic API & cache request tracing for GPterm Developer Mode (`--dev` / `D`).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Local;
use serde::{Deserialize, Serialize};

/// Maximum number of recent request traces retained in the in-memory ring buffer.
const MAX_TRACE_ENTRIES: usize = 80;

/// Origin / outcome classification of a traced MotoGP API or cache request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RequestSource {
    /// Served directly from the local disk cache without network I/O.
    CacheHit,
    /// Fresh HTTP `200` response from the MotoGP Pulselive API.
    HttpOk,
    /// Conditional `ETag` HTTP `304 Not Modified` revalidation.
    HttpNotModified,
    /// Served stale cached payload after an upstream HTTP or transport failure.
    StaleFallback,
    /// Upstream HTTP error (`424`, `404`, `5xx`, etc.) or offline cache miss.
    Error,
}

/// Single recorded API or disk-cache request for Developer Mode inspection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestTrace {
    /// Local wall-clock timestamp formatted as `HH:MM:SS`.
    pub timestamp: String,
    /// HTTP verb (`"GET"`).
    pub method: String,
    /// Endpoint path + query string (e.g., `"/results/events?seasonUuid=..."`) or full asset URL.
    pub endpoint: String,
    /// Origin / outcome classification.
    pub source: RequestSource,
    /// Compact human-readable status tag (e.g., `"CACHE"`, `"HTTP 200"`, `"HTTP 304"`, `"HTTP 424"`).
    pub status_label: String,
    /// Elapsed request duration in milliseconds.
    pub duration_ms: u64,
    /// Optional concise note (e.g., error detail or cache key).
    pub detail: Option<String>,
}

impl RequestTrace {
    /// Creates a new timestamped [`RequestTrace`] entry.
    pub fn new(
        endpoint: impl Into<String>,
        source: RequestSource,
        status_label: impl Into<String>,
        elapsed: Duration,
        detail: Option<String>,
    ) -> Self {
        let duration_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        Self {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            method: "GET".to_owned(),
            endpoint: endpoint.into(),
            source,
            status_label: status_label.into(),
            duration_ms,
            detail,
        }
    }
}

/// Thread-safe bounded ring buffer capturing MotoGP API and cache requests across async tasks.
#[derive(Debug, Clone, Default)]
pub struct RequestTracer {
    entries: Arc<Mutex<VecDeque<RequestTrace>>>,
}

impl RequestTracer {
    /// Creates a new empty [`RequestTracer`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a [`RequestTrace`] to the ring buffer, evicting the oldest entry when full.
    pub fn record(&self, trace: RequestTrace) {
        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= MAX_TRACE_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(trace);
        }
    }

    /// Returns a chronological snapshot of recorded traces (oldest first, newest last).
    pub fn snapshot(&self) -> Vec<RequestTrace> {
        self.entries
            .lock()
            .map(|guard| guard.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Clears all recorded traces.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.clear();
        }
    }

    /// Returns the current number of buffered traces.
    pub fn len(&self) -> usize {
        self.entries.lock().map_or(0, |g| g.len())
    }

    /// Returns `true` when no traces have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
