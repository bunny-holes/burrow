//! One slice per screen.

// The app draws the debug window only in the Library until it opens one (a later step), so it is in debug builds only.
#[cfg(debug_assertions)]
pub(crate) mod debug;
pub(crate) mod desk;
pub(crate) mod log;
pub(crate) mod settings;
