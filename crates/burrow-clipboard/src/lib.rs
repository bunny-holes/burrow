//! Watches the local clipboard for new text and writes text on behalf of another computer.
#![cfg_attr(not(target_os = "macos"), forbid(unsafe_code))]

#[cfg(any(target_os = "macos", test))]
mod formats;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod unsupported;
/// Watches copies while sharing is on.
#[derive(Default)]
pub struct SystemClipboard {
    #[cfg(target_os = "macos")]
    watch: Option<macos::Watch>,
}
