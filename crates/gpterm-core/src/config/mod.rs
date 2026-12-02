//! Cross-platform user configuration (`config.toml`) loaded via OS-standard project directories.

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::i18n::Locale;

/// Persistent GPterm user configuration stored in `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Preferred UI/CLI language (`None` = detect from OS environment, defaulting to English).
    pub locale: Option<Locale>,
    /// Default championship category slug/name (e.g., `"motogp"`).
    pub default_category: String,
    /// Anti-spoiler broadcast delay in seconds for live timing.
    pub broadcast_delay_secs: u16,
    /// Live timing polling interval in milliseconds (clamped >= 1000ms).
    pub live_poll_interval_ms: u64,
    /// Whether to render official images in capable terminals (disable with `--no-images`).
    pub show_images: bool,
    /// Whether to emit ANSI official colors when writing to a TTY.
    pub enable_colors: bool,
    /// Whether to render Unicode flag emojis in the TUI (set `false` or pass `--ascii-flags` for `[ES]` ASCII tags).
    pub emoji_flags: bool,
    /// Optional override for the MotoGP Pulselive API base URL.
    pub api_base_url: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            locale: None,
            default_category: "motogp".to_owned(),
            broadcast_delay_secs: 0,
            live_poll_interval_ms: 3_000,
            show_images: true,
            enable_colors: true,
            emoji_flags: true,
            api_base_url: None,
        }
    }
}

impl AppConfig {
    /// Returns the OS-standard `ProjectDirs` for GPterm (`Linux` XDG, `macOS` Library, `Windows` `AppData`, `BSD` XDG).
    pub fn project_dirs() -> Option<ProjectDirs> {
        ProjectDirs::from("org", "gpterm", "gpterm")
    }

    /// Returns the default `config.toml` path for the current platform.
    pub fn default_path() -> Option<PathBuf> {
        Self::project_dirs().map(|dirs| dirs.config_dir().join("config.toml"))
    }

    /// Loads `config.toml` from the default platform path, returning [`Self::default()`] if absent.
    pub fn load_or_default() -> CoreResult<Self> {
        let Some(path) = Self::default_path() else {
            return Ok(Self::default());
        };
        if !path.exists() {
            return Ok(Self::default());
        }
        Self::load_from_path(&path)
    }

    /// Loads configuration from a specific TOML file path.
    pub fn load_from_path(path: &Path) -> CoreResult<Self> {
        let raw = fs::read_to_string(path).map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let mut config: Self =
            toml::from_str(&raw).map_err(|err| CoreError::Config(err.to_string()))?;
        if config.live_poll_interval_ms < 1_000 {
            config.live_poll_interval_ms = 1_000;
        }
        Ok(config)
    }

    /// Persists configuration as TOML to the specified path, creating parent directories if needed.
    pub fn save_to_path(&self, path: &Path) -> CoreResult<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| CoreError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let encoded =
            toml::to_string_pretty(self).map_err(|err| CoreError::Config(err.to_string()))?;
        fs::write(path, encoded).map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Resolves the effective locale applying priority: CLI override > `config.toml` > OS env (`en` fallback).
    pub fn resolve_locale(&self, cli_override: Option<Locale>) -> Locale {
        cli_override
            .or(self.locale)
            .unwrap_or_else(Locale::detect_from_env)
    }
}
