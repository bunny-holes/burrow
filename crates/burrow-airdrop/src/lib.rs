//! The `AirDrop` port over macOS's own setting: whether `AirDrop` lets nearby devices find this Mac, read and never
//! changed, and `AirDrop`'s pane in System Settings. Other systems have no `AirDrop`.

// Only the module that reads the preference calls Core Foundation directly.
#![deny(unsafe_code)]

#[cfg(target_os = "macos")]
mod discoverable_mode;

use burrow_app::port::Sink;
use burrow_app::port::airdrop::{AirDrop, Event};

/// `AirDrop` on this computer, as the system has it.
#[derive(Default)]
pub struct SystemAirDrop;

impl AirDrop for SystemAirDrop {
    fn exists(&self) -> bool {
        cfg!(target_os = "macos")
    }

    fn check(&mut self, sink: Sink<Event>) {
        // The preferences daemon answers on its own time, so the core's thread does not wait for it.
        #[cfg(target_os = "macos")]
        std::thread::spawn(move || sink.send(Event::Checked(discoverable_mode::read())));
        #[cfg(not(target_os = "macos"))]
        drop(sink);
    }

    fn open_settings(&self) {
        #[cfg(target_os = "macos")]
        std::thread::spawn(|| {
            let result = std::process::Command::new("/usr/bin/open")
                .arg(discoverable_mode::SETTINGS)
                .status();
            if !matches!(result, Ok(status) if status.success()) {
                tracing::warn!(
                    ?result,
                    "could not open AirDrop & Handoff in System Settings"
                );
            }
        });
    }
}
