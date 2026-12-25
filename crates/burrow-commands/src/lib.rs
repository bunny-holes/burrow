//! Two ports for pairing without the code (#73). `Commands`: the running app takes `burrow key`, `burrow trust` and
//! `burrow pair --ssh` from a terminal through a channel of its own, so the app that owns the desk is the one that changes
//! it. On macOS and Linux only its user can open the channel, and on Windows, where the service runs the app, whoever is
//! signed in to the computer. `Remote`: SSH to another computer runs `burrow relay` there, which passes one line to the
//! Burrow running on that computer and its answer back.
#![cfg_attr(not(windows), forbid(unsafe_code))]

mod client;
mod endpoint;
#[cfg(windows)]
mod pipe_security;
mod server;
mod ssh;
mod terminals;
mod wire;
mod words;

pub use client::{Unanswered, ask, relay};
pub use endpoint::Endpoint;
pub use server::LocalCommands;
pub use ssh::{Ran, Runner, SshRemote, SystemSsh, config_hosts};
pub use terminals::Terminals;
pub use wire::{MAX_LINE, Reply, VERSION, read_request, request_line};
