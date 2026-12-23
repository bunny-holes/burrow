//! The desk window and the core in two processes. On Windows the core runs as SYSTEM in the session on the computer's
//! own screen, so it can put input into the sign-in screen and elevation prompts, while the window runs in the session of
//! whoever opened it, at the screen or over Remote Desktop. The core's `Presenter` and `Notifier` send what it shows down
//! a local pipe; the window's end hands it to the window's own adapters, and sends back what the user did. When the
//! screen moves to another session the core ends and another starts there, and the window goes on with that one.
//!
//! What crosses is the core's own types, between two processes of the same build: a hello makes sure of that. Only what
//! the user does in the window goes to the core, never what a port would say, so a program that opens the pipe can do
//! no more than the window.

#![deny(unsafe_code)]

mod core_end;
mod window_end;
mod wire;

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Win32 has no safe binding for a pipe's security or its owner"
)]
mod windows;

pub use core_end::{CoreEnd, Listen, PipeNotifier, PipePresenter, serve};
pub use window_end::{Error, Reach, Reached, reach};
#[cfg(windows)]
pub use windows::{CoreOfThisComputer, NamedPipe};
