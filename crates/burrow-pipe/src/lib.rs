//! The desk window and the core in two processes. On Windows the core runs as SYSTEM in the session on the computer's
//! own screen, so it can put input into the sign-in screen and elevation prompts, while the window runs in the signed-in
//! person's session, as a window must. The core's `Presenter` and `Notifier` send what it shows down a local pipe; the
//! window's end hands it to the window's own adapters, and sends back what the user did.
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
    reason = "Win32 has no safe binding for a pipe's security, its client's session and token, or its owner"
)]
mod windows;

pub use core_end::{CoreEnd, Listen, PipeNotifier, PipePresenter, serve};
pub use window_end::{Error, Greeted, WindowEnd, greet};
#[cfg(windows)]
pub use windows::{NamedPipe, connect};
pub use wire::Refusal;
