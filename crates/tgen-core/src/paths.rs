use std::env;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// XDG-style paths with sane fallbacks for Linux, macOS and Windows.
#[derive(Debug, Clone)]
pub struct Paths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub state_dir: PathBuf,
}

impl Paths {
    pub fn new() -> Result<Self> {
        let home = home_dir()?;
        let config_dir = env_path("XDG_CONFIG_HOME")
            .unwrap_or_else(|| home.join(".config"))
            .join("tgen");
        let data_dir = env_path("XDG_DATA_HOME")
            .unwrap_or_else(|| home.join(".local").join("share"))
            .join("tgen");
        let cache_dir = env_path("XDG_CACHE_HOME")
            .unwrap_or_else(|| home.join(".cache"))
            .join("tgen");
        let state_dir = env_path("XDG_STATE_HOME")
            .unwrap_or_else(|| home.join(".local").join("state"))
            .join("tgen");
        let runtime_dir = env_path("XDG_RUNTIME_DIR")
            .unwrap_or_else(env::temp_dir)
            .join("tgen");

        Ok(Self {
            config_dir,
            data_dir,
            cache_dir,
            runtime_dir,
            state_dir,
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    pub fn database_file(&self) -> PathBuf {
        self.data_dir.join("tgen.db")
    }

    pub fn session_file(&self) -> PathBuf {
        self.data_dir.join("session.json")
    }

    pub fn socket_file(&self) -> PathBuf {
        self.runtime_dir.join("daemon.sock")
    }

    pub fn log_file(&self) -> PathBuf {
        self.state_dir.join("tgen.log")
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.state_dir,
            &self.runtime_dir,
        ] {
            std::fs::create_dir_all(dir)?;
            #[cfg(unix)]
            set_dir_mode(dir, 0o700)?;
        }
        std::fs::create_dir_all(&self.cache_dir)?;
        Ok(())
    }
}

fn home_dir() -> Result<PathBuf> {
    if let Some(home) = env_path("HOME") {
        return Ok(home);
    }
    #[cfg(windows)]
    if let Some(profile) = env_path("USERPROFILE") {
        return Ok(profile);
    }
    Err(Error::Config(
        "cannot determine home directory; set HOME".to_string(),
    ))
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Ensure a file is only readable/writable by the current user on Unix.
#[cfg(unix)]
pub fn restrict_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(0o600);
    std::fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(unix)]
fn set_dir_mode(path: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(mode);
    std::fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
pub fn restrict_permissions(_path: &Path) -> Result<()> {
    Ok(())
}
