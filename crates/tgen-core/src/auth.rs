use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ejudge::EjudgeClient;
use crate::error::{Error, Result};
use crate::models::LoginResult;
use crate::paths::{Paths, restrict_permissions};

pub const ENV_LOGIN: &str = "TGEN_EJUDGE_LOGIN";
pub const ENV_PASSWORD: &str = "TGEN_EJUDGE_PASSWORD";
pub const ENV_API_KEY: &str = "TGEN_EJUDGE_API_KEY";
pub const ENV_CONTEST: &str = "TGEN_EJUDGE_CONTEST";

pub const KEYRING_SERVICE: &str = "tgeneration-tracker";
pub const KEYRING_HOST: &str = "ejudge.algocourses.ru";
pub const KIND_API_KEY: &str = "ejudge_api_key";
pub const KIND_API_KEY_INDEX: &str = "ejudge_api_key_index";
pub const KIND_SID: &str = "ejudge_sid";
pub const KIND_SESSION: &str = "ejudge_session";
pub const KIND_SESSION_INDEX: &str = "ejudge_session_index";

/// Non-secret view of the current authentication state.
#[derive(Debug, Clone, Default)]
pub struct AuthState {
    pub login: Option<String>,
    pub has_password: bool,
    pub has_api_key: bool,
    pub has_session: bool,
    pub has_keyring_sid: bool,
    pub source: AuthSource,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AuthSource {
    #[default]
    None,
    Env,
    Keyring,
    Session,
}

impl AuthState {
    pub fn from_env_and_session(paths: &Paths) -> Self {
        Self::from_env_and_session_for(paths, "default")
    }

    pub fn from_env_and_session_for(paths: &Paths, profile: &str) -> Self {
        let login = std::env::var(ENV_LOGIN).ok();
        let has_password = std::env::var(ENV_PASSWORD).is_ok();
        let env_api_key = std::env::var(ENV_API_KEY)
            .ok()
            .filter(|value| !value.is_empty());
        let keyring_api_key = keyring_load(profile, KIND_API_KEY).ok().flatten();
        let keyring_session = load_keyring_session(profile, None).ok().flatten();
        let keyring_sid = keyring_session.is_some();
        let session = load_session(paths).ok().flatten();
        let has_session = session.is_some();
        let has_api_key = env_api_key.is_some() || keyring_api_key.is_some();
        let source = if env_api_key.is_some() || has_password || login.is_some() {
            AuthSource::Env
        } else if keyring_api_key.is_some() || keyring_session.is_some() {
            AuthSource::Keyring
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
            has_keyring_sid: keyring_sid,
            source,
        }
    }

    pub fn is_authenticated(&self) -> bool {
        self.has_api_key
            || self.has_session
            || self.has_keyring_sid
            || (self.login.is_some() && self.has_password)
    }

    pub fn summary(&self) -> String {
        if self.has_api_key {
            return match self.source {
                AuthSource::Keyring => "API key (keyring)".to_string(),
                _ => "API key (env)".to_string(),
            };
        }
        if self.source == AuthSource::Keyring {
            return "SID session (keyring)".to_string();
        }
        if self.has_session {
            return "saved SID session (file)".to_string();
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

    pub fn is_expired(&self) -> bool {
        self.expire
            .is_some_and(|expire| expire <= Utc::now().timestamp())
    }
}

pub fn load_session(paths: &Paths) -> Result<Option<Session>> {
    let path = paths.session_file();
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path)?;
    let session: Session = serde_json::from_str(&text)?;
    if session.is_expired() {
        tracing::warn!("stored ejudge session is expired; run `tgen auth login`");
        return Ok(None);
    }
    Ok(Some(session))
}

pub fn save_session_insecure(paths: &Paths, session: &Session) -> Result<()> {
    paths.ensure_dirs()?;
    let path = paths.session_file();
    let text = serde_json::to_string_pretty(session)?;
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(&path, text)?;
    }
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

/// Whether a platform credential store is available.
///
/// On headless Linux without a Secret Service this is usually `false`.
pub fn keyring_available() -> bool {
    #[cfg(feature = "keyring")]
    {
        keyring::Entry::store_status().is_ok()
    }
    #[cfg(not(feature = "keyring"))]
    {
        false
    }
}

#[cfg(feature = "keyring")]
fn keyring_entry(profile: &str, kind: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(
        KEYRING_SERVICE,
        &format!("v1/{profile}/{KEYRING_HOST}/{kind}"),
    )
    .map_err(|error| Error::Auth(format!("keyring: {error}")))
}

#[cfg(feature = "keyring")]
pub fn keyring_store(profile: &str, kind: &str, value: &str) -> Result<()> {
    let entry = keyring_entry(profile, kind)?;
    entry
        .set_password(value)
        .map_err(|error| Error::Auth(format!("keyring: {error}")))
}

#[cfg(feature = "keyring")]
pub fn keyring_load(profile: &str, kind: &str) -> Result<Option<String>> {
    let entry = keyring_entry(profile, kind)?;
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(Error::Auth(format!("keyring: {error}"))),
    }
}

#[cfg(feature = "keyring")]
pub fn keyring_delete(profile: &str, kind: &str) -> Result<bool> {
    let entry = keyring_entry(profile, kind)?;
    match entry.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(error) => Err(Error::Auth(format!("keyring: {error}"))),
    }
}

#[cfg(not(feature = "keyring"))]
pub fn keyring_store(_profile: &str, _kind: &str, _value: &str) -> Result<()> {
    Err(Error::Unsupported(
        "keyring feature is disabled; rebuild with --features keyring".to_string(),
    ))
}

#[cfg(not(feature = "keyring"))]
pub fn keyring_load(_profile: &str, _kind: &str) -> Result<Option<String>> {
    Ok(None)
}

#[cfg(not(feature = "keyring"))]
pub fn keyring_delete(_profile: &str, _kind: &str) -> Result<bool> {
    Ok(false)
}

/// Store an ejudge API key, optionally scoped to a contest.
pub fn store_keyring_api_key(profile: &str, contest_id: Option<i64>, token: &str) -> Result<()> {
    if let Some(contest_id) = contest_id {
        keyring_store(profile, &format!("{KIND_API_KEY}:{contest_id}"), token)?;
        let mut contests: Vec<i64> = keyring_load(profile, KIND_API_KEY_INDEX)?
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        if !contests.contains(&contest_id) {
            contests.push(contest_id);
            contests.sort_unstable();
        }
        keyring_store(
            profile,
            KIND_API_KEY_INDEX,
            &serde_json::to_string(&contests)?,
        )?;
    }
    keyring_store(profile, KIND_API_KEY, token)
}

/// Delete generic and per-contest API keys.
pub fn delete_keyring_api_keys(profile: &str) -> Result<bool> {
    let mut removed = keyring_delete(profile, KIND_API_KEY)?;
    if let Some(raw) = keyring_load(profile, KIND_API_KEY_INDEX)? {
        if let Ok(contests) = serde_json::from_str::<Vec<i64>>(&raw) {
            for contest in contests {
                removed |= keyring_delete(profile, &format!("{KIND_API_KEY}:{contest}"))?;
            }
        }
        removed |= keyring_delete(profile, KIND_API_KEY_INDEX)?;
    }
    Ok(removed)
}

/// Load the best API key for a contest: per-contest first, then generic.
pub fn load_keyring_api_key(profile: &str, contest_id: i64) -> Result<Option<String>> {
    if let Some(token) = keyring_load(profile, &format!("{KIND_API_KEY}:{contest_id}"))? {
        return Ok(Some(token));
    }
    keyring_load(profile, KIND_API_KEY)
}

/// Load the stored ejudge session (SID + EJSID) from keyring.
///
/// Tries a per-contest entry first, then the generic one.
pub fn load_keyring_session(profile: &str, contest_id: Option<i64>) -> Result<Option<Session>> {
    if !keyring_available() {
        return Ok(None);
    }
    let mut kinds = Vec::new();
    if let Some(contest_id) = contest_id {
        kinds.push(format!("{KIND_SESSION}:{contest_id}"));
    }
    kinds.push(KIND_SESSION.to_string());
    for kind in kinds {
        if let Some(json) = keyring_load(profile, &kind)?
            && let Ok(session) = serde_json::from_str::<Session>(&json)
        {
            if session.is_expired() {
                continue;
            }
            return Ok(Some(session));
        }
    }
    Ok(None)
}

/// Store a SID+EJSID session in keyring (generic + per-contest + index).
pub fn store_keyring_session(profile: &str, session: &Session) -> Result<()> {
    let json = serde_json::to_string(session)?;
    let per_contest = format!("{KIND_SESSION}:{}", session.contest_id);
    keyring_store(profile, &per_contest, &json)?;
    keyring_store(profile, KIND_SESSION, &json)?;

    let mut contests: Vec<i64> = keyring_load(profile, KIND_SESSION_INDEX)?
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default();
    if !contests.contains(&session.contest_id) {
        contests.push(session.contest_id);
        contests.sort_unstable();
    }
    keyring_store(
        profile,
        KIND_SESSION_INDEX,
        &serde_json::to_string(&contests)?,
    )?;
    Ok(())
}

/// Delete all keyring sessions, including per-contest entries.
pub fn delete_keyring_session(profile: &str) -> Result<bool> {
    let mut removed = false;
    if let Some(raw) = keyring_load(profile, KIND_SESSION_INDEX)? {
        if let Ok(contests) = serde_json::from_str::<Vec<i64>>(&raw) {
            for contest in contests {
                removed |= keyring_delete(profile, &format!("{KIND_SESSION}:{contest}"))?;
            }
        }
        removed |= keyring_delete(profile, KIND_SESSION_INDEX)?;
    }
    removed |= keyring_delete(profile, KIND_SESSION)?;
    // Legacy raw SID keys from early v2 builds.
    removed |= keyring_delete(profile, KIND_SID)?;
    Ok(removed)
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

/// Build an authenticated ejudge client for one contest.
///
/// Priority: env API key, env login/password, keyring API key, keyring SID,
/// then the explicitly allowed insecure session file.
pub async fn ejudge_client(paths: &Paths, profile: &str, contest_id: i64) -> Result<EjudgeClient> {
    if let Ok(token) = std::env::var(ENV_API_KEY)
        && !token.is_empty()
    {
        return EjudgeClient::with_bearer(contest_id, token);
    }
    if let (Ok(login), Ok(password)) = (std::env::var(ENV_LOGIN), std::env::var(ENV_PASSWORD)) {
        let client = EjudgeClient::new(contest_id)?;
        let result = client.login_json(&login, &password).await?;
        return EjudgeClient::with_session(contest_id, result.sid, result.ejsid);
    }
    if let Some(token) = load_keyring_api_key(profile, contest_id)? {
        return EjudgeClient::with_bearer(contest_id, token);
    }
    if let Some(session) = load_keyring_session(profile, Some(contest_id))? {
        return EjudgeClient::with_session(contest_id, session.sid, session.ejsid);
    }
    if let Some(session) = load_session(paths)? {
        return EjudgeClient::with_session(contest_id, session.sid, session.ejsid);
    }
    Err(Error::Auth("нет ejudge auth".to_string()))
}

/// Client for multi-contest sync: env login/password is preferred because API
/// keys are often scoped to a single contest.
pub async fn ejudge_client_for_sync(
    paths: &Paths,
    profile: &str,
    contest_id: i64,
) -> Result<EjudgeClient> {
    if let (Ok(login), Ok(password)) = (std::env::var(ENV_LOGIN), std::env::var(ENV_PASSWORD)) {
        let client = EjudgeClient::new(contest_id)?;
        let result = client.login_json(&login, &password).await?;
        return EjudgeClient::with_session(contest_id, result.sid, result.ejsid);
    }
    ejudge_client(paths, profile, contest_id).await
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

    #[test]
    fn keyring_roundtrip_when_available() {
        if !keyring_available() {
            return;
        }
        let profile = format!("test-{}", std::process::id());
        keyring_store(&profile, KIND_SID, "dummy-sid").expect("store");
        assert_eq!(
            keyring_load(&profile, KIND_SID).expect("load").as_deref(),
            Some("dummy-sid")
        );
        assert!(keyring_delete(&profile, KIND_SID).expect("delete"));
        assert_eq!(keyring_load(&profile, KIND_SID).expect("load"), None);
    }

    #[test]
    fn keyring_session_index_deletes_per_contest_entries() {
        if !keyring_available() {
            return;
        }
        let profile = format!("test-session-{}", std::process::id());
        let make = |contest_id| Session {
            login: "1".to_string(),
            sid: format!("sid-{contest_id}"),
            ejsid: format!("ejsid-{contest_id}"),
            contest_id,
            expire: None,
            saved_at: Utc::now(),
        };
        store_keyring_session(&profile, &make(1)).expect("store 1");
        store_keyring_session(&profile, &make(2)).expect("store 2");
        assert!(
            load_keyring_session(&profile, Some(1))
                .expect("load 1")
                .is_some()
        );
        assert!(
            load_keyring_session(&profile, Some(2))
                .expect("load 2")
                .is_some()
        );
        assert!(delete_keyring_session(&profile).expect("delete"));
        assert!(
            load_keyring_session(&profile, Some(1))
                .expect("load 1")
                .is_none()
        );
        assert!(
            load_keyring_session(&profile, Some(2))
                .expect("load 2")
                .is_none()
        );
    }

    #[test]
    fn expired_session_is_rejected() {
        let session = Session {
            login: "1".to_string(),
            sid: "sid".to_string(),
            ejsid: "ejsid".to_string(),
            contest_id: 1,
            expire: Some(Utc::now().timestamp() - 1),
            saved_at: Utc::now(),
        };
        assert!(session.is_expired());
    }

    #[cfg(unix)]
    #[test]
    fn insecure_session_file_is_0600() {
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::temp_dir().join(format!(
            "tgen-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            runtime_dir: root.join("run"),
            state_dir: root.join("state"),
        };
        let session = Session {
            login: "1".to_string(),
            sid: "0123456789abcdef".to_string(),
            ejsid: "fedcba9876543210".to_string(),
            contest_id: 25010,
            expire: None,
            saved_at: Utc::now(),
        };
        save_session_insecure(&paths, &session).expect("save");
        let mode = std::fs::metadata(paths.session_file())
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_dir_all(&root);
    }
}
