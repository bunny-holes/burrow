//! Small controls drawn the same wherever they are used.

// Only the Library draws the toast and the ask dialog until what raises them comes, so they are in debug builds only.
#[cfg(debug_assertions)]
pub(crate) mod ask_dialog;
pub(crate) mod option_row;
pub(crate) mod tip;
#[cfg(debug_assertions)]
pub(crate) mod toast;
pub(crate) mod toggle;
