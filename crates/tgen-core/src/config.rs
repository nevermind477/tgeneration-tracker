use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths::Paths;

pub const DEFAULT_COURSE: &str = "c2026";
pub const DEFAULT_FILTER: &str = "c2026";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub account: AccountConfig,
    pub sync: SyncConfig,
    pub ui: UiConfig,
    pub notifications: NotificationConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountConfig {
    pub profile: String,
    pub course: String,
    pub filter: String,
    pub student: String,
}

impl Default for AccountConfig {
    fn default() -> Self {
        Self {
            profile: "default".to_string(),
            course: DEFAULT_COURSE.to_string(),
            filter: DEFAULT_FILTER.to_string(),
            student: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncConfig {
    pub refresh_interval_minutes: u64,
    pub concurrency: usize,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            refresh_interval_minutes: 15,
            concurrency: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub heatmap_period: String,
    pub recent_runs: u32,
    pub language: String,
    pub default_view: String,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            heatmap_period: "6m".to_string(),
            recent_runs: 1,
            language: "ru".to_string(),
            default_view: "compact".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationConfig {
    pub enabled: bool,
    pub deadline_hours: Vec<u32>,
    pub quiet_hours: Option<String>,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            deadline_hours: vec![24, 3, 0],
            quiet_hours: None,
        }
    }
}

impl Config {
    pub fn load(paths: &Paths) -> Result<Self> {
        Self::load_from(&paths.config_file())
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        toml::from_str(&text).map_err(Error::from)
    }

    pub fn save(&self, paths: &Paths) -> Result<PathBuf> {
        paths.ensure_dirs()?;
        let path = paths.config_file();
        self.save_to(&path)?;
        Ok(path)
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)
            .map_err(|err| Error::Config(format!("cannot serialize config: {err}")))?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}
