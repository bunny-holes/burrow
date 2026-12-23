//! Watches the local clipboard for new text and pictures, and writes them on behalf of another computer.
#![cfg_attr(not(target_os = "macos"), forbid(unsafe_code))]

#[cfg(any(windows, test))]
mod dib;
#[cfg(any(target_os = "macos", windows, test))]
mod formats;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", windows)))]
mod unsupported;
#[cfg(windows)]
mod windows;
#[cfg(any(target_os = "macos", windows))]
mod worker;
/// Watches copies while sharing is on.
#[derive(Default)]
pub struct SystemClipboard {
    #[cfg(any(target_os = "macos", windows))]
    watch: Option<worker::Watch>,
}
