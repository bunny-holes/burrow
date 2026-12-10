//! The log page's view.

mod log_view;

#[cfg(debug_assertions)]
pub(crate) use log_view::{LogLevel, LogLine};
pub(crate) use log_view::{LogState, LogView};
