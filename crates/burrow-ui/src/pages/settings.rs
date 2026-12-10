//! The settings screen: the few things Burrow cannot settle by itself.

mod ui;

pub(crate) use ui::{SettingsState, SettingsView};
// For the Library, which draws the port in every look it can have.
#[cfg(debug_assertions)]
pub(crate) use ui::PortLook;
