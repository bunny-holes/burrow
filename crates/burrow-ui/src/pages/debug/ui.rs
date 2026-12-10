//! The debug window's view.

mod debug_view;
mod sparkline;

#[cfg(debug_assertions)]
pub(crate) use debug_view::{ComputerLink, DebugComputer, DebugFacts};
pub(crate) use debug_view::{DebugActions, DebugState, DebugView, debug_window_size};
