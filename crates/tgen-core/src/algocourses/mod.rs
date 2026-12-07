//! Public algocourses.ru API and course-page parser.

mod client;
mod parse;

pub use client::AlgoCoursesClient;
pub use parse::{Deadline, parse_deadlines};

pub const BASE_URL: &str = "https://algocourses.ru";
