use anyhow::{bail, Context, Result};
use reqwest::blocking::Client;
use std::time::Duration;

use crate::{config::Config, queue::QueuedScrobble};

/// Isolates remote API transport. This endpoint is provisional and disabled by default.
pub struct ApiClient {
    client: Client,
    base_url: String,
    api_key: String,
    enabled: bool,
}

impl ApiClient {
    pub fn new(config: &Config) -> Result<Self> {
        Ok(Self {
            client: Client::builder().timeout(Duration::from_secs(20)).build()?,
            base_url: config.api_url.trim_end_matches('/').to_string(),
            api_key: config.api_key.clone(),
            enabled: config.api_enabled,
        })
    }

    pub fn is_enabled(&self) -> bool { self.enabled }

    pub fn submit(&self, item: &QueuedScrobble) -> Result<()> {
        if !self.enabled {
            bail!("remote sync is disabled until the official MDBList scrobble contract is verified");
        }
        let url = format!("{}/scrobble", self.base_url);
        let response = self.client.post(url)
            .bearer_auth(&self.api_key)
            .json(item)
            .send()
            .context("Sending playback event to MDBList")?;
        let status = response.status();
        let body = response.text().unwrap_or_default();
        if !status.is_success() {
            bail!("MDBList returned HTTP {}: {}", status, body.chars().take(500).collect::<String>());
        }
        Ok(())
    }
}
