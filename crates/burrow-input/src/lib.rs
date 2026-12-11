//! The `InputCapture` and `InputEmulation` ports over mousehop's `input-capture` and `input-emulation`: they take the
//! mouse and keyboard of this computer, and put another's into it. On macOS and Windows; on any other OS both answer that
//! they are not there yet. mousehop is a fork of lan-mouse that keeps lan-mouse's API, so the adapters and the crates go
//! by lan-mouse's names here.
//!
//! No decision is made here (`AGENTS.md`): the adapters turn lan-mouse's events into the domain's and back, and keep
//! each lan-mouse part on the thread it needs.

// Only the modules that call macOS's C functions themselves (the permissions, Universal Control) use `unsafe`, and say so.
#![deny(unsafe_code)]

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod lan_mouse;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod unsupported;

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use lan_mouse::{LanMouseCapture, LanMouseEmulation, LetGo};
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub use unsupported::{LanMouseCapture, LanMouseEmulation, LetGo};
