//! Core library for T-Generation Tracker v2.
//!
//! The crate deliberately has no CLI, QML or GUI dependencies. Everything that
//! talks to algocourses/ejudge, stores data or computes statistics lives here.

#![forbid(unsafe_code)]

pub mod algocourses;
pub mod auth;
pub mod config;
pub mod db;
pub mod ejudge;
pub mod error;
pub mod http;
pub mod models;
pub mod paths;
pub mod stats;

pub use error::{Error, Result};

/// Crate version as reported by the CLI and the daemon handshake.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// User agent used for every outbound request.
pub fn user_agent() -> String {
    format!("tgen/{VERSION} (+https://github.com/nevermind477/tgeneration-tracker)")
}
