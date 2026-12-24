use std::time::Duration;

use reqwest::Client;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);

pub fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(crate::user_agent())
        .timeout(DEFAULT_TIMEOUT)
        .gzip(true)
        .build()?)
}

pub async fn get_text(http: &Client, url: url::Url) -> Result<String> {
    const MAX_ATTEMPTS: u32 = 3;
    for attempt in 1..=MAX_ATTEMPTS {
        let response = http.get(url.clone()).send().await?;
        let status = response.status();
        let text = response.text().await?;
        if status.is_success() {
            return Ok(text);
        }
        let retryable =
            status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error();
        if retryable && attempt < MAX_ATTEMPTS {
            let delay = retry_delay(attempt);
            tracing::warn!(
                attempt,
                status = %status,
                delay_ms = delay.as_millis(),
                "request failed; retrying after backoff"
            );
            tokio::time::sleep(delay).await;
            continue;
        }
        return Err(Error::Network(format!(
            "HTTP {status} after {attempt} attempt(s)"
        )));
    }
    unreachable!("retry loop always returns")
}

fn retry_delay(attempt: u32) -> Duration {
    let base_ms = 200u64.saturating_mul(1u64 << (attempt - 1));
    let jitter_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| u64::from(value.subsec_nanos() % 100))
        .unwrap_or(0);
    Duration::from_millis(base_ms + jitter_ms).min(Duration::from_secs(2))
}

pub async fn get_json<T: DeserializeOwned>(http: &Client, url: url::Url) -> Result<T> {
    let text = get_text(http, url).await?;
    Ok(serde_json::from_str(&text)?)
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn retries_rate_limit_then_succeeds() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/retry"))
            .respond_with(ResponseTemplate::new(429))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/retry"))
            .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
            .mount(&server)
            .await;
        let client = super::client().expect("client");
        let url = reqwest::Url::parse(&format!("{}/retry", server.uri())).expect("url");
        let text = super::get_text(&client, url).await.expect("get");
        assert_eq!(text, "ok");
    }
}
