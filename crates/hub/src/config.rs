use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;
use siannlink_proto::BackendMode;

#[derive(Debug, Clone, Deserialize)]
pub struct HubConfig {
    pub bind_addr: String,
    pub mode: BackendMode,
    pub cloud: Option<CloudConfig>,
    pub local: Option<LocalConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CloudConfig {
    pub provider: String,
    pub api_key_env: String,
    pub model: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LocalConfig {
    pub whisper_model: String,
    pub llm_endpoint: String,
    pub piper_voice: String,
}

impl HubConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("failed to read hub config at {}", path.display()))?;
        let cfg: Self = toml::from_str(&raw)
            .with_context(|| format!("failed to parse TOML config at {}", path.display()))?;
        Ok(cfg)
    }
}
