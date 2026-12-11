//! What Burrow does with Quartz itself on macOS, beside mousehop's crates.

mod own_input;
mod permission;
mod universal_control;

pub(crate) use own_input::OwnInputWatch;

/// The first time the mouse and keyboard are captured: asks for the permissions, and says in the log when Universal
/// Control is on, which moves the pointer between nearby Macs as well.
pub(crate) fn on_first_start() {
    permission::ask_for_permissions();
    if universal_control::is_on() {
        tracing::warn!(
            "Universal Control is on, and moves the pointer between nearby Macs too: turn off \"Allow your pointer and \
             keyboard to move between any nearby Mac or iPad\" in System Settings › Displays › Advanced while using Burrow"
        );
    }
}
