//! The rules of a shared desk: computers, the desk, the shelf and notices. No I/O, no clock, no runtime: time and ids
//! are arguments, so every rule is a plain function a test can call.

#![forbid(unsafe_code)]

mod clipboard;
mod computer;
mod desk;
mod fingerprint;
mod gesture;
mod input;
mod notice;
mod pairing;
mod port_number;
mod shelf;
mod time;

pub use clipboard::{CLIPBOARD_LIMIT, ClipboardText, Copied, TooBig};
pub use computer::{Computer, ComputerId, ComputerName, Nearby, Os};
pub use desk::{Arranger, Cell, DESK_COLUMNS, DESK_ROWS, Desk, Join, Placed, Toward};
pub use fingerprint::Fingerprint;
pub use gesture::{Gesture, GesturePhase, OpenGesture, SystemMotion};
pub use input::{Button, Edge, Input, KeyCode, Press};
pub use notice::{Delivery, Notice, NoticeKind, STARTUP_QUIET, WindowFocus, is_startup_burst};
pub use pairing::{PAIRING_PATIENCE, PAIRING_TRIES, PairingCode};
pub use port_number::{PortNumber, PortRange};
pub use shelf::{Heard, OnShelf, SHELF_CAPACITY, Shelf, Standing};
pub use time::Timestamp;
