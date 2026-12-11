//! lan-mouse's parts for macOS and Windows, each on a thread of its own.

mod capture;
mod convert;
mod emulation;
mod worker;

pub use capture::LanMouseCapture;
pub use emulation::{LanMouseEmulation, LetGo};
