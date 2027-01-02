//! Conversations in the Antigravity desktop app. Only one of its sidecars can create them,
//! so rolane queues a job and its own sidecar takes it from there.

pub mod agentapi;
pub mod app_process;
pub mod handover;
pub mod install;
pub mod queue;
pub mod setup;
pub mod sidecar;

use std::ffi::{OsStr, OsString};

/// The `PATH` of the sidecar's programs: its own, which holds `agentapi`, then the folders
/// it was installed with, since the app's may not hold `git`.
pub fn search_path(own: &OsStr, installed: &str) -> Result<OsString, String> {
    let folders = std::env::split_paths(own).chain(std::env::split_paths(installed));
    std::env::join_paths(folders).map_err(|error| format!("cannot set up the PATH: {error}"))
}
