//! Cross-platform disk cache for MotoGP API JSON responses and official visual assets.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use gpterm_api::Etag;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::debug;

use crate::config::AppConfig;
use crate::error::{CoreError, CoreResult};

/// Default TTL for completed historical seasons (30 days).
pub const HISTORICAL_TTL: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Default TTL for active/current season data such as calendars and standings (5 minutes).
pub const CURRENT_SEASON_TTL: Duration = Duration::from_secs(5 * 60);

/// Default TTL for season/category metadata lists (6 hours).
pub const METADATA_TTL: Duration = Duration::from_secs(6 * 60 * 60);

/// Default TTL for downloaded official visual assets (flags, circuit layouts, portraits: 30 days).
pub const ASSET_TTL: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Cached binary visual asset (PNG, JPG, SVG) stored under `cache_dir()/assets/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedAsset {
    /// Raw asset bytes.
    pub bytes: Vec<u8>,
    /// Optional MIME content type reported by the upstream asset server.
    pub content_type: Option<String>,
    /// Optional `ETag` used for `If-None-Match` conditional revalidation.
    pub etag: Option<Etag>,
}

/// Result of looking up a binary visual asset in [`DiskCache`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetCacheLookup {
    /// Asset is present on disk and fresh according to TTL/policy.
    Fresh(CachedAsset),
    /// Asset is present on disk but expired; its `etag` can be used for `304 Not Modified` revalidation.
    Stale(CachedAsset),
    /// No cached copy exists on disk.
    Miss,
}

#[derive(Debug, Serialize, Deserialize)]
struct AssetMeta {
    cached_at: DateTime<Utc>,
    url: String,
    content_type: Option<String>,
    etag: Option<Etag>,
}

/// Caching strategy requested by the caller or CLI flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CachePolicy {
    /// Serve fresh cached entries; fetch from network on miss or expiry.
    #[default]
    Normal,
    /// Bypass cache reads and force a fresh network fetch, updating the cache afterwards.
    ForceRefresh,
    /// Never contact the network; serve cached entries even if expired, or return [`CoreError::OfflineCacheMiss`].
    OfflineOnly,
}

/// Summary statistics of the local disk cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheStats {
    /// Root cache directory on disk.
    pub root_dir: PathBuf,
    /// Total number of cached files.
    pub entry_count: usize,
    /// Total disk usage in bytes.
    pub total_bytes: u64,
}

/// Report returned after clearing the disk cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheClearReport {
    /// Root cache directory cleared.
    pub root_dir: PathBuf,
    /// Number of cache files removed.
    pub removed_entries: usize,
    /// Approximate bytes reclaimed.
    pub freed_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheEnvelope<T> {
    cached_at: DateTime<Utc>,
    key: String,
    payload: T,
}

/// Filesystem-backed JSON cache organized under OS-standard cache directories.
#[derive(Debug, Clone)]
pub struct DiskCache {
    root_dir: PathBuf,
}

impl DiskCache {
    /// Creates a disk cache rooted at the OS-standard GPterm cache directory.
    ///
    /// Falls back to a temporary directory subpath only if the OS provides no home/cache directory.
    pub fn default_location() -> Self {
        let root_dir = AppConfig::project_dirs().map_or_else(
            || std::env::temp_dir().join("gpterm-cache"),
            |dirs| dirs.cache_dir().to_path_buf(),
        );
        Self { root_dir }
    }

    /// Creates a disk cache rooted at an explicit directory (ideal for tests).
    pub fn with_root(root_dir: impl Into<PathBuf>) -> Self {
        Self {
            root_dir: root_dir.into(),
        }
    }

    /// Returns the root cache directory.
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    /// Reads a cached JSON payload if present and fresh according to `ttl` and `policy`.
    pub fn read_json<T: DeserializeOwned>(
        &self,
        key: &str,
        ttl: Duration,
        policy: CachePolicy,
    ) -> CoreResult<Option<T>> {
        if policy == CachePolicy::ForceRefresh {
            return Ok(None);
        }

        let path = self.entry_path("http", key);
        if !path.exists() {
            return Ok(None);
        }

        let raw = fs::read_to_string(&path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;

        let Ok(envelope) = serde_json::from_str::<CacheEnvelope<T>>(&raw) else {
            debug!(key, "ignoring corrupted or schema-drifted cache entry");
            return Ok(None);
        };

        if policy == CachePolicy::OfflineOnly {
            return Ok(Some(envelope.payload));
        }

        let age = Utc::now()
            .signed_duration_since(envelope.cached_at)
            .to_std()
            .unwrap_or(Duration::ZERO);
        if age <= ttl {
            debug!(key, age_secs = age.as_secs(), "disk cache hit");
            Ok(Some(envelope.payload))
        } else {
            debug!(key, age_secs = age.as_secs(), "disk cache expired");
            Ok(None)
        }
    }

    /// Reads any cached JSON payload regardless of TTL (used as graceful stale fallback).
    pub fn read_stale_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let path = self.entry_path("http", key);
        let raw = fs::read_to_string(&path).ok()?;
        let envelope = serde_json::from_str::<CacheEnvelope<T>>(&raw).ok()?;
        Some(envelope.payload)
    }

    /// Writes a JSON payload into the disk cache atomically (best-effort temp-then-rename).
    pub fn write_json<T: Serialize>(&self, key: &str, payload: &T) -> CoreResult<()> {
        let path = self.entry_path("http", key);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        let envelope = CacheEnvelope {
            cached_at: Utc::now(),
            key: key.to_owned(),
            payload,
        };
        let encoded = serde_json::to_vec(&envelope)?;

        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, encoded).map_err(|source| CoreError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        fs::rename(&tmp_path, &path).map_err(|source| CoreError::Io { path, source })?;
        Ok(())
    }

    /// Looks up a binary visual asset (`PNG`, `JPG`, `SVG`) in `cache_dir()/assets/`.
    pub fn read_asset(
        &self,
        url: &str,
        ttl: Duration,
        policy: CachePolicy,
    ) -> CoreResult<AssetCacheLookup> {
        let (bin_path, meta_path) = self.asset_paths(url);
        if !bin_path.exists() || !meta_path.exists() {
            return Ok(AssetCacheLookup::Miss);
        }

        let meta_raw = fs::read_to_string(&meta_path).map_err(|source| CoreError::Io {
            path: meta_path.clone(),
            source,
        })?;
        let Ok(meta) = serde_json::from_str::<AssetMeta>(&meta_raw) else {
            return Ok(AssetCacheLookup::Miss);
        };
        let bytes = fs::read(&bin_path).map_err(|source| CoreError::Io {
            path: bin_path,
            source,
        })?;
        let asset = CachedAsset {
            bytes,
            content_type: meta.content_type,
            etag: meta.etag,
        };

        if policy == CachePolicy::ForceRefresh {
            return Ok(AssetCacheLookup::Stale(asset));
        }
        if policy == CachePolicy::OfflineOnly {
            return Ok(AssetCacheLookup::Fresh(asset));
        }

        let age = Utc::now()
            .signed_duration_since(meta.cached_at)
            .to_std()
            .unwrap_or(Duration::ZERO);
        if age <= ttl {
            Ok(AssetCacheLookup::Fresh(asset))
        } else {
            Ok(AssetCacheLookup::Stale(asset))
        }
    }

    /// Writes a binary visual asset and its metadata sidecar into `cache_dir()/assets/`.
    pub fn write_asset(&self, url: &str, asset: &CachedAsset) -> CoreResult<()> {
        let (bin_path, meta_path) = self.asset_paths(url);
        if let Some(parent) = bin_path.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        let tmp_bin = bin_path.with_extension("bin.tmp");
        fs::write(&tmp_bin, &asset.bytes).map_err(|source| CoreError::Io {
            path: tmp_bin.clone(),
            source,
        })?;
        fs::rename(&tmp_bin, &bin_path).map_err(|source| CoreError::Io {
            path: bin_path,
            source,
        })?;

        let meta = AssetMeta {
            cached_at: Utc::now(),
            url: url.to_owned(),
            content_type: asset.content_type.clone(),
            etag: asset.etag.clone(),
        };
        let encoded_meta = serde_json::to_vec(&meta)?;
        let tmp_meta = meta_path.with_extension("meta.tmp");
        fs::write(&tmp_meta, encoded_meta).map_err(|source| CoreError::Io {
            path: tmp_meta.clone(),
            source,
        })?;
        fs::rename(&tmp_meta, &meta_path).map_err(|source| CoreError::Io {
            path: meta_path,
            source,
        })?;
        Ok(())
    }

    /// Refreshes the cached timestamp of an existing asset after a `304 Not Modified` response.
    pub fn touch_asset(&self, url: &str, asset: &CachedAsset) -> CoreResult<()> {
        let (_, meta_path) = self.asset_paths(url);
        if let Some(parent) = meta_path.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let meta = AssetMeta {
            cached_at: Utc::now(),
            url: url.to_owned(),
            content_type: asset.content_type.clone(),
            etag: asset.etag.clone(),
        };
        let encoded = serde_json::to_vec(&meta)?;
        fs::write(&meta_path, encoded).map_err(|source| CoreError::Io {
            path: meta_path,
            source,
        })?;
        Ok(())
    }

    /// Materializes a cached visual asset under `cache_dir()/assets/preview/<hash>.<ext>`
    /// with a proper image extension (`.png`, `.jpg`, `.webp`, `.svg`) so native OS image
    /// viewers (`xdg-open`, `open`, `start`) can open the high-resolution file directly.
    pub fn materialize_asset_file(&self, url: &str, asset: &CachedAsset) -> CoreResult<PathBuf> {
        let ext = infer_asset_extension(url, asset.content_type.as_deref(), &asset.bytes);
        let hex = sha256_hex(url);
        let dir = self.root_dir.join("assets").join("preview");
        let path = dir.join(format!("{hex}.{ext}"));

        if let Ok(meta) = fs::metadata(&path)
            && u64::try_from(asset.bytes.len()).ok() == Some(meta.len())
        {
            return Ok(path);
        }

        fs::create_dir_all(&dir).map_err(|source| CoreError::Io {
            path: dir.clone(),
            source,
        })?;

        let tmp_path = dir.join(format!("{hex}.{ext}.tmp"));
        fs::write(&tmp_path, &asset.bytes).map_err(|source| CoreError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        fs::rename(&tmp_path, &path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    }

    /// Collects current entry count and total byte size across all cached subdirectories.
    pub fn info(&self) -> CoreResult<CacheStats> {
        let mut entry_count = 0_usize;
        let mut total_bytes = 0_u64;

        if self.root_dir.exists() {
            walk_stats(&self.root_dir, &mut entry_count, &mut total_bytes)?;
        }

        Ok(CacheStats {
            root_dir: self.root_dir.clone(),
            entry_count,
            total_bytes,
        })
    }

    /// Removes all cached files under `root_dir`.
    pub fn clear(&self) -> CoreResult<CacheClearReport> {
        let before = self.info()?;
        if self.root_dir.exists() {
            fs::remove_dir_all(&self.root_dir).map_err(|source| CoreError::Io {
                path: self.root_dir.clone(),
                source,
            })?;
        }
        Ok(CacheClearReport {
            root_dir: before.root_dir,
            removed_entries: before.entry_count,
            freed_bytes: before.total_bytes,
        })
    }

    fn entry_path(&self, namespace: &str, key: &str) -> PathBuf {
        let hex = sha256_hex(key);
        self.root_dir.join(namespace).join(format!("{hex}.json"))
    }

    fn asset_paths(&self, url: &str) -> (PathBuf, PathBuf) {
        let hex = sha256_hex(url);
        let dir = self.root_dir.join("assets");
        (
            dir.join(format!("{hex}.bin")),
            dir.join(format!("{hex}.meta.json")),
        )
    }
}

fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

fn infer_asset_extension(url: &str, content_type: Option<&str>, bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return "png";
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "jpg";
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "webp";
    }
    if bytes.starts_with(b"GIF8") {
        return "gif";
    }
    let head = std::str::from_utf8(&bytes[..bytes.len().min(512)]).unwrap_or("");
    let trimmed = head.trim_start();
    if trimmed.starts_with("<svg")
        || (trimmed.starts_with("<?xml") && trimmed.to_ascii_lowercase().contains("<svg"))
    {
        return "svg";
    }

    if let Some(ct) = content_type {
        let lower = ct.to_ascii_lowercase();
        if lower.contains("svg") {
            return "svg";
        }
        if lower.contains("png") {
            return "png";
        }
        if lower.contains("jpeg") || lower.contains("jpg") {
            return "jpg";
        }
        if lower.contains("webp") {
            return "webp";
        }
    }

    let path_part = url.split(['?', '#']).next().unwrap_or("");
    match Path::new(path_part).extension().and_then(|e| e.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("svg") => "svg",
        Some(ext) if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") => "jpg",
        Some(ext) if ext.eq_ignore_ascii_case("webp") => "webp",
        _ => "png",
    }
}

fn walk_stats(dir: &Path, count: &mut usize, bytes: &mut u64) -> CoreResult<()> {
    let entries = fs::read_dir(dir).map_err(|source| CoreError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| CoreError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let meta = entry.metadata().map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        if meta.is_dir() {
            walk_stats(&path, count, bytes)?;
        } else if meta.is_file() {
            *count += 1;
            *bytes += meta.len();
        }
    }
    Ok(())
}
