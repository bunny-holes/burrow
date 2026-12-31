//! Authenticated replacements for the bundles published by the Burrow release workflow.

#![forbid(unsafe_code)]

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "mac.rs"]
mod platform;

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "windows.rs"]
mod platform;

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(windows, target_arch = "x86_64")
))]
mod github;
#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(windows, target_arch = "x86_64")
))]
mod supported;
#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(windows, target_arch = "x86_64")
))]
pub use supported::GitHubUpdates;

#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(windows, target_arch = "x86_64")
)))]
pub use unavailable::GitHubUpdates;

/// No package is published for this platform.
#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(windows, target_arch = "x86_64")
)))]
mod unavailable {
    use burrow_app::port::Sink;
    use burrow_app::port::updates::{Error, Event, Release, Updates};
    use tokio::runtime::Handle;

    pub struct GitHubUpdates;

    impl GitHubUpdates {
        pub fn new(_: Handle) -> Self {
            Self
        }
    }

    impl Updates for GitHubUpdates {
        fn installed(&self) -> Option<Release> {
            None
        }
        fn list(&mut self, sink: Sink<Event>) {
            sink.send(Event::Listed(Vec::new()));
        }
        fn prepare(&mut self, _: Release, sink: Sink<Event>) {
            sink.send(Event::Failed(Error::Install));
        }
        fn install(&mut self) -> Result<(), Error> {
            Err(Error::Install)
        }
        fn cancel(&mut self) {}
    }
}
