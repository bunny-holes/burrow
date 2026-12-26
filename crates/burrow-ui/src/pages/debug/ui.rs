//! The debug window's view and its screen.

mod debug_screen;
mod debug_view;

pub(crate) use debug_screen::DebugScreen;
pub(crate) use debug_view::{ComputerLink, DebugComputer, DebugFacts, DebugState, debug_border};
// For the Library, which draws the window as it stands.
#[cfg(debug_assertions)]
pub(crate) use debug_view::{DebugView, debug_window_size};
