use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn write_config(base: &std::path::Path) {
    let config_dir = base.join("config/tgen");
    fs::create_dir_all(&config_dir).expect("config dir");
    fs::write(
        config_dir.join("config.toml"),
        r#"[account]
profile = "cli-integration"
course = "c2026"
filter = "c2026"
student = "Mock User"
"#,
    )
    .expect("config");
}

fn command(base: &std::path::Path, server_uri: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tgen"));
    command
        .env("XDG_CONFIG_HOME", base.join("config"))
        .env("XDG_DATA_HOME", base.join("data"))
        .env("XDG_STATE_HOME", base.join("state"))
        .env("XDG_RUNTIME_DIR", base.join("run"))
        .env("TGEN_EJUDGE_BASE", server_uri)
        .env("TGEN_ALGOCOURSES_BASE", server_uri)
        .env("TGEN_EJUDGE_PASSWORD", "mock-secret");
    command
}

#[tokio::test]
async fn login_sync_uses_ejudge_run_time() {
    let server = MockServer::start().await;
    let run_time_1 = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_secs()
        - 2 * 86400) as i64;
    let run_time_2 = run_time_1 + 86400;

    Mock::given(method("POST"))
        .and(path("/cgi-bin/new-client"))
        .and(query_param("action", "login-json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "ok": true,
            "result": {
                "user_id": 1,
                "user_login": "mock",
                "user_name": "Mock User",
                "SID": "mock-sid",
                "EJSID": "mock-ejsid",
                "contest_id": 25010
            }
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cgi-bin/new-client"))
        .and(query_param("action", "list-runs-json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "ok": true,
            "result": {"runs": [
                {"run_id": 1001, "prob_id": 1, "run_time": run_time_1, "status": 8, "score": 1},
                {"run_id": 1002, "prob_id": 2, "run_time": run_time_2, "status": 8, "score": 1}
            ]}
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/standings/c2026/c2026"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "contests": [{"contest_id": 25010, "name": "Mock Contest", "problems": [
                {"short": "A", "long": "Task A"}, {"short": "B", "long": "Task B"}
            ]}],
            "standings": [{"name": "Mock User", "place": "1", "score": 2,
                "per_contests": [{"tasks": [1, 1], "upsolving": [1, 1], "score": 2}]}]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/courses/c2026"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"<div class="course course-badge"><div class="lesson_date">1 декабря 2026 г.</div><div class="lesson_topic">Mock</div><a href="/courses/c2026/standings/25010">Результаты</a><div class="contest_name">Дедлайн: 19.12.2099 16:00</div></div>"#,
        ))
        .mount(&server)
        .await;

    let unique = format!(
        "tgen-cli-integration-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    );
    let base = std::env::temp_dir().join(unique);
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).expect("base");
    write_config(&base);

    let login = command(&base, &server.uri())
        .args([
            "auth",
            "login",
            "--contest",
            "25010",
            "--login",
            "mock",
            "--insecure-store",
        ])
        .output()
        .expect("login");
    assert!(
        login.status.success(),
        "login failed: {}",
        String::from_utf8_lossy(&login.stderr)
    );

    let sync = command(&base, &server.uri())
        .args(["sync", "--json"])
        .output()
        .expect("sync");
    assert!(
        sync.status.success(),
        "sync failed: {}",
        String::from_utf8_lossy(&sync.stderr)
    );
    let stdout = String::from_utf8_lossy(&sync.stdout);
    assert!(stdout.contains("\"runs\": 2"), "{stdout}");

    let streak = command(&base, &server.uri())
        .args(["streak", "--json"])
        .output()
        .expect("streak");
    assert!(streak.status.success());
    let stdout = String::from_utf8_lossy(&streak.stdout);
    assert!(stdout.contains("\"current\": 2"), "{stdout}");
    assert!(stdout.contains("\"tracked_solved\": 2"), "{stdout}");
    let _ = fs::remove_dir_all(&base);
}
