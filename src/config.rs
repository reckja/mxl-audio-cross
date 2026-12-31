//! Configuration from environment variables (platform contract V1, V6). Nothing is hard coded.
use anyhow::{anyhow, Context, Result};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub web_port: u16,
    pub state_dir: PathBuf,
    /// If set, every changing API call needs `Authorization: Bearer <token>`.
    pub api_token: Option<String>,
    pub shutdown_timeout_s: u64,
    pub log_level: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        // TODO_: the default web port is not fixed by the platform yet, so it is required.
        let web_port = get("WEB_PORT")
            .ok_or_else(|| anyhow!("WEB_PORT is required"))?
            .parse()
            .context("WEB_PORT must be a port number")?;
        Ok(Self {
            web_port,
            state_dir: get("STATE_DIR").unwrap_or_else(|| "/config".into()).into(),
            api_token: get("API_TOKEN").filter(|t| !t.is_empty()),
            shutdown_timeout_s: get("SHUTDOWN_TIMEOUT_S")
                .map(|v| v.parse())
                .transpose()
                .context("SHUTDOWN_TIMEOUT_S must be a number")?
                .unwrap_or(10),
            log_level: get("LOG_LEVEL").unwrap_or_else(|| "info".into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn port_is_required_and_defaults_apply() {
        assert!(Config::from_lookup(|_| None).is_err());
        let c = Config::from_lookup(|k| (k == "WEB_PORT").then(|| "9000".to_string())).unwrap();
        assert_eq!(
            (c.web_port, c.shutdown_timeout_s, c.api_token),
            (9000, 10, None)
        );
        assert!(Config::from_lookup(|k| (k == "WEB_PORT").then(|| "x".to_string())).is_err());
    }
}
