use anyhow::{Context, Result};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub api_key: String,
    #[serde(default = "default_api_url")]
    pub api_url: String,
    #[serde(default = "default_poll_seconds")]
    pub poll_interval_seconds: u64,
    #[serde(default = "default_queue_seconds")]
    pub queue_interval_seconds: u64,
    #[serde(default)]
    pub api_enabled: bool,
}

fn default_api_url() -> String { "https://api.mdblist.com".into() }
fn default_poll_seconds() -> u64 { 5 }
fn default_queue_seconds() -> u64 { 60 }

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Could not read config at {}", path.display()))?;
        let config: Self = toml::from_str(&raw).context("Invalid TOML configuration")?;
        anyhow::ensure!(!config.api_key.trim().is_empty(), "api_key must not be empty");
        anyhow::ensure!(config.poll_interval_seconds > 0, "poll_interval_seconds must be greater than zero");
        anyhow::ensure!(config.queue_interval_seconds > 0, "queue_interval_seconds must be greater than zero");
        Ok(config)
    }

    pub fn poll_interval(&self) -> Duration {
        Duration::from_secs(self.poll_interval_seconds)
    }
}

pub fn default_config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mdblist-scrobbler")
        .join("config.toml")
}

pub fn default_database_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mdblist-scrobbler")
        .join("queue.sqlite3")
}
