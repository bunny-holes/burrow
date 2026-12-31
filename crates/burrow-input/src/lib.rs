//! The `InputCapture` and `InputEmulation` ports over jeopseon's `input` module: they take the mouse and keyboard of
//! this computer, and put another's into it. jeopseon does it on macOS and Windows; on any other OS both ports answer
//! that it cannot be done there.
//!
//! No decision is made here (`AGENTS.md`), but those the plan gives the adapter (`PLAN.md` §0), which must work when the
//! core does not: the release keys take the captured pointer and keyboard back, and so does a capture the core stops
//! keeping (`KEEP_FOR`). The rest turns jeopseon's events into the port's and back.

// Only modules calling OS APIs directly may use `unsafe`.
#![deny(unsafe_code)]

mod capture;
mod convert;
mod emulation;
mod lease;
mod permissions;
mod progress;
mod release_keys;
#[cfg(target_os = "macos")]
mod screen;
#[cfg(target_os = "macos")]
mod universal_control;
#[cfg(target_os = "macos")]
mod wake;

pub use capture::SystemInputCapture;
pub use emulation::{LetGo, SystemInputEmulation};
pub use permissions::permissions_report;
