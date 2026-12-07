use reqwest::header::{AUTHORIZATION, COOKIE, LOCATION};
use reqwest::multipart::{Form, Part};
use reqwest::{Client, StatusCode};
use scraper::{ElementRef, Html, Selector};
use url::Url;

use crate::error::{Error, Result};
use crate::http;
use crate::models::{EjudgeResponse, LoginResult, RunInfo, RunsResult};

use super::{BASE_URL, CGI_PATH};

#[derive(Clone)]
enum Auth {
    None,
    Session { sid: String, ejsid: String },
    Bearer(String),
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Auth::None => f.write_str("Auth::None"),
            Auth::Session { .. } => {
                f.write_str("Auth::Session { sid: <redacted>, ejsid: <redacted> }")
            }
            Auth::Bearer(_) => f.write_str("Auth::Bearer(<redacted>)"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SubmitOutcome {
    pub http_status: u16,
    pub location: Option<String>,
    pub ok_hint: bool,
}

#[derive(Clone)]
pub struct CreatedApiKey {
    pub token: String,
    pub secret: Option<String>,
}

impl std::fmt::Debug for CreatedApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreatedApiKey")
            .field("token", &"<redacted>")
            .field("secret", &"<redacted>")
            .finish()
    }
}

#[derive(Clone)]
pub struct EjudgeClient {
    http: Client,
    base: Url,
    contest_id: i64,
    auth: Auth,
}

impl std::fmt::Debug for EjudgeClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EjudgeClient")
            .field("base", &self.base.as_str())
            .field("contest_id", &self.contest_id)
            .field("auth", &self.auth)
            .finish()
    }
}

impl EjudgeClient {
    pub fn new(contest_id: i64) -> Result<Self> {
        let base = base_url();
        Self::with_auth(contest_id, &base, Auth::None)
    }

    pub fn with_sid(contest_id: i64, sid: impl Into<String>) -> Result<Self> {
        Self::with_session(contest_id, sid, "")
    }

    pub fn with_session(
        contest_id: i64,
        sid: impl Into<String>,
        ejsid: impl Into<String>,
    ) -> Result<Self> {
        let base = base_url();
        Self::with_auth(
            contest_id,
            &base,
            Auth::Session {
                sid: sid.into(),
                ejsid: ejsid.into(),
            },
        )
    }

    pub fn with_bearer(contest_id: i64, token: impl Into<String>) -> Result<Self> {
        let base = base_url();
        Self::with_auth(
            contest_id,
            &base,
            Auth::Bearer(normalize_bearer(&token.into())),
        )
    }

    /// Test/dev constructor with a custom base URL and no auth.
    pub fn with_base(contest_id: i64, base: impl AsRef<str>) -> Result<Self> {
        Self::with_auth(contest_id, base.as_ref(), Auth::None)
    }

    /// Test/dev constructor with a bearer token and custom base URL.
    pub fn with_bearer_base(
        contest_id: i64,
        base: impl AsRef<str>,
        token: impl Into<String>,
    ) -> Result<Self> {
        Self::with_auth(
            contest_id,
            base.as_ref(),
            Auth::Bearer(normalize_bearer(&token.into())),
        )
    }

    /// Test/dev constructor with a SID/EJSID session and custom base URL.
    pub fn with_session_base(
        contest_id: i64,
        base: impl AsRef<str>,
        sid: impl Into<String>,
        ejsid: impl Into<String>,
    ) -> Result<Self> {
        Self::with_auth(
            contest_id,
            base.as_ref(),
            Auth::Session {
                sid: sid.into(),
                ejsid: ejsid.into(),
            },
        )
    }

    fn with_auth(contest_id: i64, base: &str, auth: Auth) -> Result<Self> {
        Ok(Self {
            http: http::client()?,
            base: Url::parse(base)?,
            contest_id,
            auth,
        })
    }

    pub fn contest_id(&self) -> i64 {
        self.contest_id
    }

    /// `POST ?contest_id=..&action=login-json` with login/password.
    pub async fn login_json(&self, login: &str, password: &str) -> Result<LoginResult> {
        let url = self.action_url("login-json", None)?;
        let response = self
            .http
            .post(url)
            .form(&[("login", login), ("password", password)])
            .send()
            .await
            .map_err(request_error)?;
        let status = response.status();
        let text = response.text().await.map_err(request_error)?;
        let envelope: EjudgeResponse<LoginResult> =
            serde_json::from_str(&text).map_err(|error| {
                Error::Auth(format!(
                    "ejudge login failed (HTTP {status}): non-JSON response: {error}"
                ))
            })?;
        if !envelope.ok {
            let message = envelope
                .error
                .map(|error| error.summary())
                .unwrap_or_else(|| format!("login failed with HTTP {status}"));
            return Err(Error::Auth(message));
        }
        envelope
            .result
            .ok_or_else(|| Error::Auth("login response has no result".to_string()))
    }

    /// `GET ?action=list-runs-json[&prob_id=..]`.
    pub async fn list_runs(&self, prob_id: Option<i64>) -> Result<Vec<RunInfo>> {
        let extra = prob_id.map(|value| ("prob_id".to_string(), value.to_string()));
        let url = self.action_url("list-runs-json", extra)?;
        let response = self
            .http
            .get(url)
            .headers(self.auth_headers()?)
            .send()
            .await
            .map_err(request_error)?;
        let status = response.status();
        let text = response.text().await.map_err(request_error)?;
        let envelope: EjudgeResponse<RunsResult> = serde_json::from_str(&text).map_err(|err| {
            Error::Parse(format!("ejudge returned non-JSON (HTTP {status}): {err}"))
        })?;
        if !envelope.ok {
            let message = envelope
                .error
                .map(|error| error.summary())
                .unwrap_or_else(|| format!("list-runs failed with HTTP {status}"));
            return Err(Error::Auth(message));
        }
        Ok(envelope
            .result
            .map(|result| result.runs)
            .unwrap_or_default())
    }

    /// `GET ?action=run-status-json&run_id=..&enable_content=1`.
    pub async fn run_status(&self, run_id: i64, enable_content: bool) -> Result<serde_json::Value> {
        let mut extra = vec![("run_id".to_string(), run_id.to_string())];
        if enable_content {
            extra.push(("enable_content".to_string(), "1".to_string()));
        }
        let url = self.action_url_many("run-status-json", extra)?;
        let response = self
            .http
            .get(url)
            .headers(self.auth_headers()?)
            .send()
            .await
            .map_err(request_error)?;
        let status = response.status();
        let text = response.text().await.map_err(request_error)?;
        let envelope: EjudgeResponse<serde_json::Value> =
            serde_json::from_str(&text).map_err(|err| {
                Error::Parse(format!("ejudge returned non-JSON (HTTP {status}): {err}"))
            })?;
        if !envelope.ok {
            let message = envelope
                .error
                .map(|error| error.summary())
                .unwrap_or_else(|| format!("run-status failed with HTTP {status}"));
            return Err(Error::Auth(message));
        }
        envelope
            .result
            .ok_or_else(|| Error::Parse("run-status has no result".to_string()))
    }

    /// Create a new API key through `action=create-api-key`.
    ///
    /// Requires a SID+EJSID session (not a bearer token). The secret is shown
    /// once; the token is enough for `Authorization: Bearer AQAA<token>`.
    pub async fn create_api_key(&self, duration_seconds: i64) -> Result<CreatedApiKey> {
        let Auth::Session { sid, .. } = &self.auth else {
            return Err(Error::Auth(
                "creating an API key requires login/password (SID session), not an API key"
                    .to_string(),
            ));
        };
        let url = self.action_url("create-api-key", None)?;
        let duration = duration_seconds.to_string();
        let response = self
            .http
            .post(url)
            .headers(self.auth_headers()?)
            .form(&[("SID", sid.as_str()), ("key_duration", duration.as_str())])
            .send()
            .await
            .map_err(request_error)?;
        let status = response.status();
        let body = response.text().await.map_err(request_error)?;
        if !status.is_success() {
            return Err(Error::Auth(format!(
                "create-api-key failed with HTTP {status}"
            )));
        }
        if body.contains("Too many API keys") {
            return Err(Error::Auth(
                "ejudge limit reached: 10 API keys per user".to_string(),
            ));
        }
        parse_created_api_key(&body)
    }

    /// `GET ?action=view-source&run_id=..` and extract the `<pre>` block.
    pub async fn view_source(&self, run_id: i64) -> Result<String> {
        let url = self.action_url(
            "view-source",
            Some(("run_id".to_string(), run_id.to_string())),
        )?;
        let response = self
            .http
            .get(url)
            .headers(self.auth_headers()?)
            .send()
            .await
            .map_err(request_error)?;
        let status = response.status();
        let body = response.text().await.map_err(request_error)?;
        if !status.is_success() {
            return Err(Error::Auth(format!(
                "view-source failed with HTTP {status}"
            )));
        }
        let document = Html::parse_document(&body);
        let selector = Selector::parse("pre")
            .map_err(|error| Error::Parse(format!("invalid pre selector: {error:?}")))?;
        let source = document
            .select(&selector)
            .map(|element| element.text().collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        if source.trim().is_empty() {
            return Err(Error::Auth(
                "source is not available or hidden by the contest".to_string(),
            ));
        }
        Ok(source)
    }

    /// Submit a source file through the classic multipart form.
    pub async fn submit(
        &self,
        prob_id: i64,
        lang_id: i64,
        filename: &str,
        source: Vec<u8>,
    ) -> Result<SubmitOutcome> {
        let url = self.action_url("submit-run", None)?;
        let part = Part::bytes(source)
            .file_name(filename.to_string())
            .mime_str("text/plain")?;

        let mut form = Form::new()
            .text("contest_id", self.contest_id.to_string())
            .text("prob_id", prob_id.to_string())
            .text("lang_id", lang_id.to_string())
            .text("action_40", "Отправить!")
            .part("file", part);

        if let Auth::Session { sid, .. } = &self.auth {
            form = form.text("SID", sid.clone());
        }

        let response = self
            .http
            .post(url)
            .headers(self.auth_headers()?)
            .multipart(form)
            .send()
            .await
            .map_err(request_error)?;

        let status = response.status();
        let location = response
            .headers()
            .get(LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = response.text().await.map_err(request_error)?;
        let lower = body.to_lowercase();
        let ok_hint = status.is_success()
            && !lower.contains("error")
            && !lower.contains("ошибка")
            && !lower.contains("invalid");

        Ok(SubmitOutcome {
            http_status: status.as_u16(),
            location,
            ok_hint,
        })
    }

    fn action_url(&self, action: &str, extra: Option<(String, String)>) -> Result<Url> {
        self.action_url_many(action, extra.into_iter().collect())
    }

    fn action_url_many(&self, action: &str, extra: Vec<(String, String)>) -> Result<Url> {
        let mut url = self.base.join(CGI_PATH)?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("contest_id", &self.contest_id.to_string());
            query.append_pair("action", action);
            if let Auth::Session { sid, .. } = &self.auth {
                query.append_pair("SID", sid);
            }
            for (key, value) in extra {
                query.append_pair(&key, &value);
            }
        }
        Ok(url)
    }

    fn auth_headers(&self) -> Result<reqwest::header::HeaderMap> {
        let mut headers = reqwest::header::HeaderMap::new();
        match &self.auth {
            Auth::Bearer(token) => {
                let value = format!("Bearer {token}");
                headers.insert(
                    AUTHORIZATION,
                    value
                        .parse()
                        .map_err(|_| Error::Auth("invalid bearer token".to_string()))?,
                );
            }
            Auth::Session { ejsid, .. } if !ejsid.is_empty() => {
                let value = format!("EJSID={ejsid}");
                headers.insert(
                    COOKIE,
                    value
                        .parse()
                        .map_err(|_| Error::Auth("invalid EJSID cookie".to_string()))?,
                );
            }
            _ => {}
        }
        Ok(headers)
    }
}

fn request_error(error: reqwest::Error) -> Error {
    Error::Network(format!("ejudge request failed: {}", error.without_url()))
}

fn normalize_bearer(token: &str) -> String {
    if token.starts_with("AQAA") {
        token.to_string()
    } else {
        format!("AQAA{token}")
    }
}

fn base_url() -> String {
    std::env::var("TGEN_EJUDGE_BASE").unwrap_or_else(|_| BASE_URL.to_string())
}

fn parse_created_api_key(html: &str) -> Result<CreatedApiKey> {
    let document = Html::parse_document(html);
    let token = ["API key token", "Токен API ключа"]
        .iter()
        .find_map(|label| labeled_value(&document, label))
        .filter(|value| is_api_token(value))
        .ok_or_else(|| Error::Parse("API key token not found on ejudge page".to_string()))?;
    let secret = ["API key secret", "Секрет API ключа"]
        .iter()
        .find_map(|label| labeled_value(&document, label))
        .filter(|value| is_api_token(value));
    Ok(CreatedApiKey { token, secret })
}

fn labeled_value(document: &Html, label: &str) -> Option<String> {
    let selector = Selector::parse("td").ok()?;
    for cell in document.select(&selector) {
        let text = cell.text().collect::<String>();
        let normalized = text.trim().trim_end_matches(':').trim();
        if normalized.eq_ignore_ascii_case(label) {
            return cell
                .next_siblings()
                .filter_map(ElementRef::wrap)
                .find(|element| element.value().name() == "td")
                .map(|element| element.text().collect::<String>().trim().to_string());
        }
    }
    None
}

fn is_api_token(value: &str) -> bool {
    value.len() == 43
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

impl SubmitOutcome {
    pub fn is_success(&self) -> bool {
        self.ok_hint && StatusCode::from_u16(self.http_status).is_ok_and(|s| s.is_success())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_created_api_key_from_labeled_table() {
        let token = "A".repeat(43);
        let secret = "B".repeat(43);
        let html = format!(
            r#"<h2>API key created</h2>
            <table>
              <tr><td>API key token</td><td><tt>{token}</tt></td></tr>
              <tr><td>API key secret</td><td><tt>{secret}</tt></td></tr>
            </table>"#
        );
        let created = parse_created_api_key(&html).expect("key");
        assert_eq!(created.token, token);
        assert_eq!(created.secret.as_deref(), Some(secret.as_str()));
    }

    #[test]
    fn normalizes_bearer_prefix() {
        assert_eq!(normalize_bearer("AQAAx"), "AQAAx");
        assert_eq!(normalize_bearer("x"), "AQAAx");
    }
}
