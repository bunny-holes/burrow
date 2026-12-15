//! The pointer window: while the mouse and keyboard are not this computer's own, where they are and the button that
//! brings them back, over every other window.

mod api;
mod ui;

pub(crate) use ui::{POINTER_WINDOW_SIZE, PointerScreen, pointer_border};
// For the Library, which draws the window in both directions.
#[cfg(debug_assertions)]
pub(crate) use ui::{PointerActions, PointerState, PointerView};
