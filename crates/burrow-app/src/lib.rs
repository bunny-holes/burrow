//! The core: `State`, `Msg`, `Effect`, `update`, the ports and the loop that drives them. Every decision is made
//! here, in `update`; adapters only translate.

#![forbid(unsafe_code)]

pub mod port;
pub mod remote_screen;

mod airdrop;
mod clipboard;
mod connections;
mod control;
mod dialing;
mod effect;
mod held;
mod identity;
mod keys;
mod logged;
mod mailbox;
mod msg;
mod news;
mod pairing;
mod places;
mod remote_desktop;
mod run;
mod snapshot;
mod state;
mod tailscale;
mod update;
mod updates;

pub use effect::Effect;
pub use identity::identity_key;
pub use mailbox::{Inbox, Outbox, mailbox};
pub use msg::Msg;
pub use run::{Ports, run};
pub use snapshot::{
    AutomaticUpdates, CertificateThere, ClipboardSize, ComputerStatus, Connection, DeskJoin,
    Disagreement, DiscoveryStatus, Far, InControl, InputStatus, LastClipboard, ListeningStatus,
    NamedPlace, OnDesk, PairingAsk, Reach, RemoteDesktopThere, SecureDesktop, Sharing, Snapshot,
    Toast, TrustAsk, UpdateStatus, WindowNotice, WindowToast,
};
pub use state::{Ending, State};
pub use update::{Changed, update};
