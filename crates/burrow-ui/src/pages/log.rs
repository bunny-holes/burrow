//! The log screen: what this computer did, line by line, to read and to copy into a bug report.

mod ui;

pub(crate) use ui::{LogState, LogView};
// For the Library, which draws the draft's lines: the core keeps no log yet.
#[cfg(debug_assertions)]
pub(crate) use ui::{LogLevel, LogLine};
