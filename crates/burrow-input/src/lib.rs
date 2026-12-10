//! The `InputCapture` and `InputEmulation` ports over lan-mouse's `input-capture` and `input-emulation`: they take the mouse
//! and keyboard of this computer, and put another's into it. On macOS and Windows; on any other OS both answer that they
//! are not there yet.
//!
//! No decision is made here (`AGENTS.md`): the adapters turn lan-mouse's events into the domain's and back, and keep
//! each lan-mouse part on the thread it needs.

#![forbid(unsafe_code)]

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod lan_mouse;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod unsupported;

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use lan_mouse::{LanMouseCapture, LanMouseEmulation};
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub use unsupported::{LanMouseCapture, LanMouseEmulation};
