//! The Remote Desktop port over Windows's own settings (#133): whether this computer takes connections, and turning it
//! on when the core asks. Other systems have none here.

// Only the module that asks the firewall calls COM.
#![deny(unsafe_code)]

#[cfg(windows)]
mod firewall;
#[cfg(any(windows, test))]
mod settings;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
use std::sync::{Arc, Mutex};

use burrow_app::port::Sink;
use burrow_app::port::remote_desktop::{Event, RemoteDesktop};

/// Remote Desktop to this computer, as Windows has it.
#[derive(Default)]
pub struct SystemRemoteDesktop {
    /// Held from reading the settings until what was read is told, so events come in the order they were read.
    #[cfg(windows)]
    turn: Arc<Mutex<()>>,
}

impl RemoteDesktop for SystemRemoteDesktop {
    fn exists(&self) -> bool {
        cfg!(windows)
    }

    #[cfg(windows)]
    fn check(&mut self, sink: Sink<Event>) {
        self.in_turn(move || sink.send(Event::Checked(windows::status())));
    }

    #[cfg(not(windows))]
    fn check(&mut self, _sink: Sink<Event>) {}

    #[cfg(windows)]
    fn turn_on(&mut self, sink: Sink<Event>) {
        self.in_turn(move || sink.send(Event::Tried(windows::turn_on())));
    }

    #[cfg(not(windows))]
    fn turn_on(&mut self, _sink: Sink<Event>) {}
}

#[cfg(windows)]
impl SystemRemoteDesktop {
    /// Runs `work` on a thread of its own, since the firewall and the services answer in their own time, and one at a
    /// time.
    fn in_turn(&self, work: impl FnOnce() + Send + 'static) {
        let turn = Arc::clone(&self.turn);
        std::thread::spawn(move || {
            let _turn = turn
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            work();
        });
    }
}
