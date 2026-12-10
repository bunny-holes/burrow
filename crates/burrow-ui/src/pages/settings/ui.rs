//! The settings page's view.

mod controls;
mod settings_view;

#[cfg(debug_assertions)]
pub(crate) use settings_view::PortLook;
pub(crate) use settings_view::{SettingsState, SettingsView};
