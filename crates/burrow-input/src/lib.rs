//! The `InputCapture` and `InputEmulation` ports over jeopseon's `input` module: they take the mouse and keyboard of
//! this computer, and put another's into it. jeopseon does it on macOS and Windows; on any other OS both ports answer
//! that it cannot be done there.
//!
//! No decision is made here (`AGENTS.md`), but one the plan gives the adapter (`PLAN.md` §0): the release keys take
//! the captured pointer and keyboard back without the core. The rest turns jeopseon's events into the port's and back.

// Only the module that calls a macOS C function itself (Universal Control) uses `unsafe`, and says so.
#![deny(unsafe_code)]

mod capture;
mod convert;
mod emulation;
mod permissions;
mod release_keys;
#[cfg(target_os = "macos")]
mod universal_control;

pub use capture::SystemInputCapture;
pub use emulation::{LetGo, SystemInputEmulation};
pub use permissions::permissions_report;
