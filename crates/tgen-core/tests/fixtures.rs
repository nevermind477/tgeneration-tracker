use std::path::PathBuf;

use tgen_core::algocourses::parse_deadlines;
use tgen_core::models::{EjudgeResponse, LoginResult, RunsResult, StandingsPayload};

fn fixture(path: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures");
    std::fs::read_to_string(root.join(path)).expect("fixture")
}

#[test]
fn parses_standings_fixture() {
    let payload: StandingsPayload =
        serde_json::from_str(&fixture("algocourses/standings_c2026.json")).expect("json");
    assert_eq!(payload.standings.len(), 3);
    assert_eq!(payload.standings[1].place, "2-3");
    assert_eq!(payload.contests[1].contest_id, 25010);
    assert!(payload.find_student("петров пётр").is_some());
}

#[test]
fn parses_course_deadlines_fixture() {
    let deadlines =
        parse_deadlines(&fixture("algocourses/course_c2026.html"), "c2026").expect("parse");
    assert_eq!(deadlines.len(), 2);
    assert_eq!(deadlines[0].contest_id, "25009");
    assert_eq!(deadlines[1].contest_id, "25010");
}

#[test]
fn parses_ejudge_login_and_runs_fixtures() {
    let login: EjudgeResponse<LoginResult> =
        serde_json::from_str(&fixture("ejudge/login_ok.json")).expect("login");
    assert!(login.ok);
    assert_eq!(login.result.expect("result").contest_id, 25010);

    let error: EjudgeResponse<LoginResult> =
        serde_json::from_str(&fixture("ejudge/login_error.json")).expect("error");
    assert!(!error.ok);
    assert_eq!(
        error.error.expect("error body").symbol,
        "ERR_PERMISSION_DENIED"
    );

    let runs: EjudgeResponse<RunsResult> =
        serde_json::from_str(&fixture("ejudge/list_runs.json")).expect("runs");
    let runs = runs.result.expect("result").runs;
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[1].verdict(), "Accepted");
}
