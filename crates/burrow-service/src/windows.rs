//! The Windows end: the service as the Service Control Manager runs it, the core's process, and installing.

mod core;
mod firewall;
mod install;
mod programs;
mod search_path;
mod service;

use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::HANDLE;

pub use install::{
    Installed, Status, install, restart_after_update, resume_after_update, status, uninstall,
};
pub use service::{Config, run};

/// The service's name, the one Burrow 1.x's service had too: installing replaces that one.
const NAME: &str = "Burrow";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "this needs an administrator: run it from a terminal opened with \"Run as administrator\""
    )]
    NotAdministrator,
    #[error("{0}")]
    Failed(String),
}

impl Error {
    fn failed(what: &str, error: impl std::fmt::Display) -> Self {
        Self::Failed(format!("{what}: {error}"))
    }
}

fn handle(object: &impl AsRawHandle) -> HANDLE {
    HANDLE(object.as_raw_handle())
}
