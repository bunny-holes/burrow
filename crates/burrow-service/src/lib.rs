//! Burrow's Windows service. It only supervises: it starts Burrow's core as SYSTEM in the session on the computer's own
//! screen, starts it again there when the screen moves to another session or the core ends, and stops it when the
//! service stops. Running as SYSTEM in that session, the core can follow the desktop that takes input, so it reaches the
//! lock screen, the sign-in screen and elevation prompts, unless it was installed to leave them alone. The desk window
//! talks to it over `burrow-pipe`.
//!
//! What the service decides, and what its installation changes, is plain (`supervisor`, `firewall`, `secure_desktop`,
//! `command_line`, `terminal_program`, `search_path`) and tested on every OS; the Windows end only does it.

#![deny(unsafe_code)]

mod command_line;
pub mod firewall;
mod search_path;
mod secure_desktop;
pub mod supervisor;
mod terminal_program;
mod told_to_stop;

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Win32 has no safe binding for starting a process as SYSTEM in another session, nor for the screen's session"
)]
mod windows;

pub use command_line::command_line;
pub use secure_desktop::SecureDesktop;
pub use terminal_program::for_a_terminal;
pub use told_to_stop::stop_when_input_ends;
#[cfg(windows)]
pub use windows::{
    Config, Error, Installed, Status, install, restart_after_update, resume_after_update, run,
    status, uninstall,
};

/// A one-time startup argument. It never changes the service's permanent command line.
pub const SHARING_STOPPED: &str = "--sharing-stopped";

/// What the person who installs the service said. What they left out stays as it was.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Asked {
    /// Whom the firewall lets in.
    pub allowed: firewall::Choice,
    pub secure_desktop: Option<SecureDesktop>,
}
