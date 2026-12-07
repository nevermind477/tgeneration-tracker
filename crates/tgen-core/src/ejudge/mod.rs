//! Authenticated ejudge client. See `.opencode/skills/ejudge-protocol`.

mod client;

pub use client::{EjudgeClient, SubmitOutcome};

pub const BASE_URL: &str = "https://ejudge.algocourses.ru";
pub const CGI_PATH: &str = "/cgi-bin/new-client";
