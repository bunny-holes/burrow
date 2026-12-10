//! The debug window's view and its screen.

mod debug_screen;
mod debug_view;
mod sparkline;

pub(crate) use debug_screen::DebugScreen;
pub(crate) use debug_view::{ComputerLink, DebugComputer, DebugFacts, DebugState};
#[cfg(debug_assertions)]
pub(crate) use debug_view::{DebugActions, DebugView};
