use serde::{Deserialize, Serialize};

/// Generic envelope used by ejudge JSON actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EjudgeResponse<T> {
    pub ok: bool,
    #[serde(default)]
    pub server_time: Option<i64>,
    #[serde(default)]
    pub action: Option<String>,
    pub result: Option<T>,
    pub error: Option<EjudgeErrorBody>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EjudgeErrorBody {
    #[serde(default)]
    pub num: i64,
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub log_id: String,
}

impl EjudgeErrorBody {
    pub fn summary(&self) -> String {
        if self.symbol.is_empty() {
            self.message.clone()
        } else if self.message.is_empty() {
            self.symbol.clone()
        } else {
            format!("{}: {}", self.symbol, self.message)
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct LoginResult {
    pub user_id: i64,
    #[serde(default)]
    pub user_login: String,
    #[serde(default)]
    pub user_name: Option<String>,
    #[serde(rename = "SID")]
    pub sid: String,
    #[serde(rename = "EJSID")]
    pub ejsid: String,
    #[serde(default)]
    pub contest_id: i64,
    #[serde(default)]
    pub expire: Option<i64>,
}

impl std::fmt::Debug for LoginResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginResult")
            .field("user_id", &self.user_id)
            .field("user_login", &self.user_login)
            .field("user_name", &self.user_name)
            .field("sid", &"<redacted>")
            .field("ejsid", &"<redacted>")
            .field("contest_id", &self.contest_id)
            .field("expire", &self.expire)
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunsResult {
    #[serde(default)]
    pub runs: Vec<RunInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunInfo {
    pub run_id: i64,
    #[serde(default)]
    pub prob_id: i64,
    #[serde(default)]
    pub run_time: i64,
    #[serde(default)]
    pub status: i64,
    #[serde(default)]
    pub failed_test: Option<i64>,
    #[serde(default)]
    pub passed_tests: Option<i64>,
    #[serde(default)]
    pub score: Option<i64>,
}

impl RunInfo {
    pub fn verdict(&self) -> &'static str {
        status_label(self.status)
    }
}

/// Mapping from ejudge `RUN_*` status values to short human labels.
pub fn status_label(status: i64) -> &'static str {
    match status {
        0 => "OK",
        1 => "CE",
        2 => "RTE",
        3 => "TL",
        4 => "PE",
        5 => "WA",
        6 => "CF",
        7 => "Partial",
        8 => "Accepted",
        9 => "Ignored",
        10 => "DQ",
        11 => "Pending",
        12 => "ML",
        13 => "Security",
        14 => "Style",
        15 => "Wall TL",
        16 => "Pending review",
        17 => "Rejected",
        18 => "Skipped",
        19 => "Sync",
        23 => "Summoned",
        95 => "Full rejudge",
        96 => "Running",
        97 => "Compiled",
        98 => "Compiling",
        99 => "Available",
        _ => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_statuses() {
        assert_eq!(status_label(0), "OK");
        assert_eq!(status_label(5), "WA");
        assert_eq!(status_label(3), "TL");
        assert_eq!(status_label(8), "Accepted");
        assert_eq!(status_label(999), "Unknown");
    }

    #[test]
    fn parses_login_envelope() {
        let payload: EjudgeResponse<LoginResult> = serde_json::from_str(
            r#"{
                "ok": true,
                "result": {
                    "user_id": 1,
                    "user_login": "123",
                    "SID": "0123456789abcdef",
                    "EJSID": "fedcba9876543210",
                    "contest_id": 25010
                }
            }"#,
        )
        .expect("login");
        assert!(payload.ok);
        assert_eq!(payload.result.expect("result").sid, "0123456789abcdef");
    }
}
