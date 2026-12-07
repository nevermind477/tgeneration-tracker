//! Domain models shared by CLI, daemon and (later) Tauri.

pub mod algocourses;
pub mod ejudge;

pub use algocourses::{Contest, PerContest, Problem, StandingsPayload, StudentStanding};
pub use ejudge::{EjudgeErrorBody, EjudgeResponse, LoginResult, RunInfo, RunsResult, status_label};
