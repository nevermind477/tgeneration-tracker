use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::models::LoginResult;
use crate::paths::{Paths, restrict_permissions};

pub const ENV_LOGIN: &str = "TGEN_EJUDGE_LOGIN";
pub const ENV_PASSWORD: &str = "TGEN_EJUDGE_PASSWORD";
pub const ENV_API_KEY: &str = "TGEN_EJUDGE_API_KEY";
pub const ENV_CONTEST: &str = "TGEN_EJUDGE_CONTEST";

/// Non-secret view of the current authentication state.
#[derive(Debug, Clone, Default)]
pub struct AuthState {
    pub login: Option<String>,
    pub has_password: bool,
    pub has_api_key: bool,
    pub has_session: bool,
    pub source: AuthSource,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AuthSource {
    #[default]
    None,
    Env,
    Session,
}

impl AuthState {
    pub fn from_env_and_session(paths: &Paths) -> Self {
        let login = std::env::var(ENV_LOGIN).ok();
        let has_password = std::env::var(ENV_PASSWORD).is_ok();
        let has_api_key = std::env::var(ENV_API_KEY).is_ok();
        let session = load_session(paths).ok().flatten();
        let has_session = session.is_some();
        let source = if has_api_key || has_password || login.is_some() {
            AuthSource::Env
        } else if has_session {
            AuthSource::Session
        } else {
            AuthSource::None
        };
        Self {
            login: login.or_else(|| session.as_ref().map(|s| s.login.clone())),
            has_password,
            has_api_key,
            has_session,
            source,
        }
    }

    pub fn is_authenticated(&self) -> bool {
        self.has_api_key || self.has_session || (self.login.is_some() && self.has_password)
    }

    pub fn summary(&self) -> String {
        if self.has_api_key {
            return "API key (env)".to_string();
        }
        if self.has_session {
            return "saved SID session".to_string();
        }
        if self.login.is_some() && self.has_password {
            return "login/password (env)".to_string();
        }
        "anonymous".to_string()
    }
}

/// Session persisted only with `--insecure-store`. Prefer OS keyring later.
#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub login: String,
    pub sid: String,
    pub ejsid: String,
    pub contest_id: i64,
    pub expire: Option<i64>,
    pub saved_at: DateTime<Utc>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("login", &self.login)
            .field("sid", &"<redacted>")
            .field("ejsid", &"<redacted>")
            .field("contest_id", &self.contest_id)
            .field("expire", &self.expire)
            .field("saved_at", &self.saved_at)
            .finish()
    }
}

impl Session {
    pub fn from_login(result: &LoginResult) -> Self {
        Self {
            login: result.user_login.clone(),
            sid: result.sid.clone(),
            ejsid: result.ejsid.clone(),
            contest_id: result.contest_id,
            expire: result.expire,
            saved_at: Utc::now(),
        }
    }
}

pub fn load_session(paths: &Paths) -> Result<Option<Session>> {
    let path = paths.session_file();
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)?;
    let session = serde_json::from_str(&text)?;
    Ok(Some(session))
}

pub fn save_session_insecure(paths: &Paths, session: &Session) -> Result<()> {
    paths.ensure_dirs()?;
    let path = paths.session_file();
    let text = serde_json::to_string_pretty(session)?;
    std::fs::write(&path, text)?;
    restrict_permissions(&path)?;
    Ok(())
}

pub fn clear_session(paths: &Paths) -> Result<bool> {
    let path = paths.session_file();
    if path.exists() {
        std::fs::remove_file(path)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Redact secret-looking values before logging a URL or message.
pub fn redact(value: &str) -> String {
    let mut output = value.to_string();
    for key in ["SID=", "EJSID=", "token=", "api_key=", "password="] {
        output = redact_after(&output, key);
    }
    output
}

fn redact_after(value: &str, key: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(index) = rest.find(key) {
        let (before, after) = rest.split_at(index + key.len());
        result.push_str(before);
        let end = after
            .find(|ch: char| ['&', ' ', '\n'].contains(&ch))
            .unwrap_or(after.len());
        result.push_str("***");
        rest = &after[end..];
    }
    result.push_str(rest);
    result
}

pub fn read_env_secret(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

pub fn session_path(paths: &Paths) -> std::path::PathBuf {
    // Small helper for diagnostics without exposing contents.
    paths.session_file()
}

/// Validate that a file looks like a source file before submit.
pub fn validate_source(path: &Path) -> Result<u64> {
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(Error::Config(format!("{} is not a file", path.display())));
    }
    if metadata.len() == 0 {
        return Err(Error::Config("source file is empty".to_string()));
    }
    if metadata.len() > 1024 * 1024 {
        return Err(Error::Config(
            "source file is larger than 1 MiB".to_string(),
        ));
    }
    Ok(metadata.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_query_secrets() {
        let value = "/cgi-bin/new-client?contest_id=1&SID=0123456789abcdef&action=list-runs-json";
        let redacted = redact(value);
        assert!(!redacted.contains("0123456789abcdef"));
        assert!(redacted.contains("SID=***"));
    }
}
