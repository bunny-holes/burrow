//! The rules of a shared desk: computers, the shelf and notices. No I/O, no clock, no runtime: time and ids are
//! arguments, so every rule is a plain function a test can call.

#![forbid(unsafe_code)]

mod computer;
mod notice;
mod shelf;
mod time;

pub use computer::{Computer, ComputerId, ComputerName, Nearby, Os};
pub use notice::{Delivery, Notice, NoticeKind, STARTUP_QUIET, WindowFocus, is_startup_burst};
pub use shelf::{Heard, SHELF_CAPACITY, Shelf};
pub use time::Timestamp;
