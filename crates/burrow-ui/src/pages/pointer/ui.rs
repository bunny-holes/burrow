//! The pointer window's view and its screen.

mod pointer_screen;
mod pointer_view;

pub(crate) use pointer_screen::PointerScreen;
pub(crate) use pointer_view::{POINTER_WINDOW_SIZE, PointerState, pointer_border};
#[cfg(debug_assertions)]
pub(crate) use pointer_view::{PointerActions, PointerView};
