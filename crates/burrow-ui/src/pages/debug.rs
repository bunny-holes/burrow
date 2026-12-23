//! The debug window: how each computer answers, and the facts to check when something looks wrong.

mod api;
mod ui;

pub(crate) use ui::{DebugScreen, debug_border};
// For the Library, which draws the draft's computers and facts: the core gives the window none of those yet.
#[cfg(debug_assertions)]
pub(crate) use ui::{
    ComputerLink, DebugActions, DebugComputer, DebugFacts, DebugState, DebugView, debug_window_size,
};
