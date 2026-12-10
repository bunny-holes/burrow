//! The debug window: how each computer answers, and the facts to check when something looks wrong.

mod ui;

pub(crate) use ui::{DebugActions, DebugState, DebugView, debug_window_size};
// For the Library, which draws the draft's computers and facts: the core gives the window neither yet.
#[cfg(debug_assertions)]
pub(crate) use ui::{ComputerLink, DebugComputer, DebugFacts};
