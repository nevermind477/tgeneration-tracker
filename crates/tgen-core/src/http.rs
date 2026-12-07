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
    let response = http.get(url).send().await?;
    let status = response.status();
    let text = response.text().await?;
    if !status.is_success() {
        return Err(Error::Network(format!("HTTP {status}")));
    }
    Ok(text)
}

pub async fn get_json<T: DeserializeOwned>(http: &Client, url: url::Url) -> Result<T> {
    let text = get_text(http, url).await?;
    Ok(serde_json::from_str(&text)?)
}
