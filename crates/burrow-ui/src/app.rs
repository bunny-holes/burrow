//! The top layer: segments named by purpose, no slices.

mod closing;
mod keymap;
#[cfg(debug_assertions)]
pub(crate) mod library;
mod motion;
pub(crate) mod notifier;
mod root;
pub(crate) mod theme;
#[cfg(target_os = "macos")]
pub(crate) mod tray;
pub(crate) mod window;
