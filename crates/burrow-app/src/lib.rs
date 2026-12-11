//! The core: `State`, `Msg`, `Effect`, `update`, the ports and the loop that drives them. Every decision is made
//! here, in `update`; adapters only translate.

#![forbid(unsafe_code)]

pub mod port;

mod clipboard;
mod connections;
mod control;
mod dialing;
mod effect;
mod held;
mod identity;
mod logged;
mod mailbox;
mod msg;
mod run;
mod snapshot;
mod state;
mod update;

pub use effect::Effect;
pub use identity::identity_key;
pub use mailbox::{Inbox, Outbox, mailbox};
pub use msg::Msg;
pub use run::{Ports, run};
pub use snapshot::{
    ClipboardSize, ComputerStatus, Connection, DeskJoin, DiscoveryStatus, InputStatus,
    LastClipboard, ListeningStatus, OnDesk, Sharing, Snapshot, WindowNotice,
};
pub use state::State;
pub use update::{Changed, update};
