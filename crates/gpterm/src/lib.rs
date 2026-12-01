//! GPterm CLI library surface exposed for clean integration testing and `main.rs` dispatch.

pub mod cli;
pub mod output;
pub mod runner;

use std::io::{self, IsTerminal};

use anyhow::Result;
use clap::Parser;
use gpterm_api::{ClientConfig, MotoGpHttpClient};
use gpterm_core::{AppConfig, DiskCache, MotoGpService};

pub use cli::Cli;
pub use runner::run_cli;

/// Parses process arguments, loads configuration and disk cache, and executes the requested command.
pub async fn run_from_env() -> Result<()> {
    let cli = Cli::parse();
    let config = AppConfig::load_or_default()?;

    let client_config = match &config.api_base_url {
        Some(base_url) => ClientConfig::with_base_url(base_url.clone()),
        None => ClientConfig::default(),
    };
    let client = MotoGpHttpClient::new(client_config)?;
    let cache = DiskCache::default_location();
    let service = MotoGpService::new(client, cache, cli.cache_policy());

    let is_tty = io::stdout().is_terminal();
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();

    run_cli(&cli, &config, &service, is_tty, &mut stdout, &mut stderr).await
}
