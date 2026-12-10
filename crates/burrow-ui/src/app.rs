//! The top layer: segments named by purpose, no slices.

mod keymap;
#[cfg(debug_assertions)]
pub(crate) mod library;
mod motion;
pub(crate) mod notifier;
mod root;
pub(crate) mod theme;
pub(crate) mod window;
