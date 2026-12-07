use wiremock::matchers::{body_string_contains, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use tgen_core::ejudge::EjudgeClient;

fn fixture(path: &str) -> String {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures");
    std::fs::read_to_string(root.join(path)).expect("fixture")
}

#[tokio::test]
async fn list_runs_sends_sid_and_ejsid_cookie() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/cgi-bin/new-client"))
        .and(query_param("SID", "0123456789abcdef"))
        .and(header("cookie", "EJSID=fedcba9876543210"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("ejudge/list_runs.json")))
        .expect(1)
        .mount(&server)
        .await;

    let client = EjudgeClient::with_session_base(
        25010,
        server.uri(),
        "0123456789abcdef",
        "fedcba9876543210",
    )
    .expect("client");
    let runs = client.list_runs(None).await.expect("runs");
    assert_eq!(runs.len(), 3);
}

#[tokio::test]
async fn list_runs_uses_bearer_and_parses_fixture() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/cgi-bin/new-client"))
        .and(query_param("contest_id", "25010"))
        .and(query_param("action", "list-runs-json"))
        .and(header("authorization", "Bearer AQAAtest-key"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("ejudge/list_runs.json")))
        .expect(1)
        .mount(&server)
        .await;

    let client = EjudgeClient::with_bearer_base(25010, server.uri(), "test-key").expect("client");
    let runs = client.list_runs(None).await.expect("runs");
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].verdict(), "Accepted");
}

#[tokio::test]
async fn creates_api_key_and_parses_secret() {
    let server = MockServer::start().await;
    let token = "T".repeat(43);
    let secret = "S".repeat(43);
    let body = format!(
        "<h2>API key created</h2><table>\
         <tr><td>API key token</td><td><tt>{token}</tt></td></tr>\
         <tr><td>API key secret</td><td><tt>{secret}</tt></td></tr>\
         </table>"
    );
    Mock::given(method("POST"))
        .and(path("/cgi-bin/new-client"))
        .and(query_param("action", "create-api-key"))
        .and(header("cookie", "EJSID=fedcba9876543210"))
        .and(body_string_contains("SID=0123456789abcdef"))
        .and(body_string_contains("key_duration=3600"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .expect(1)
        .mount(&server)
        .await;

    let client = EjudgeClient::with_session_base(
        25010,
        server.uri(),
        "0123456789abcdef",
        "fedcba9876543210",
    )
    .expect("client");
    let created = client.create_api_key(3600).await.expect("create");
    assert_eq!(created.token, token);
    assert_eq!(created.secret.as_deref(), Some(secret.as_str()));
}

#[tokio::test]
async fn login_json_posts_credentials_and_parses_result() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/cgi-bin/new-client"))
        .and(query_param("contest_id", "25010"))
        .and(query_param("action", "login-json"))
        .and(body_string_contains("login=test-user"))
        .and(body_string_contains("password=test-pass"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("ejudge/login_ok.json")))
        .expect(1)
        .mount(&server)
        .await;

    let client = EjudgeClient::with_base(25010, server.uri()).expect("client");
    let result = client
        .login_json("test-user", "test-pass")
        .await
        .expect("login");
    assert_eq!(result.user_id, 100001);
    assert_eq!(result.contest_id, 25010);
}

#[tokio::test]
async fn view_source_extracts_pre_block() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/cgi-bin/new-client"))
        .and(query_param("action", "view-source"))
        .and(query_param("run_id", "1001"))
        .and(header("authorization", "Bearer AQAAtest-key"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string("<html><pre>int main() { return 0; }</pre></html>"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = EjudgeClient::with_bearer_base(25010, server.uri(), "test-key").expect("client");
    let source = client.view_source(1001).await.expect("source");
    assert!(source.contains("int main"));
}

#[tokio::test]
async fn transport_error_does_not_leak_sid() {
    let client = EjudgeClient::with_session_base(
        25010,
        "http://127.0.0.1:1",
        "0123456789abcdef",
        "fedcba9876543210",
    )
    .expect("client");
    let error = client
        .list_runs(None)
        .await
        .expect_err("must fail")
        .to_string();
    assert!(error.contains("ejudge request failed"));
    assert!(!error.contains("0123456789abcdef"));
}

#[tokio::test]
async fn login_json_surfaces_permission_denied() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(query_param("action", "login-json"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("ejudge/login_error.json")),
        )
        .mount(&server)
        .await;

    let client = EjudgeClient::with_base(25010, server.uri()).expect("client");
    let error = client
        .login_json("test-user", "wrong")
        .await
        .expect_err("must fail");
    assert!(error.to_string().contains("ERR_PERMISSION_DENIED"));
}
