//! The Remote Desktop port over jeopseon's `remote_desktop` (#133): whether this computer takes connections, and
//! turning it on when the core asks. jeopseon reads and changes Windows's own settings; other systems have none.

#![forbid(unsafe_code)]

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use burrow_app::port::Sink;
use burrow_app::port::remote_desktop::{Event, RemoteDesktop};
use burrow_domain::RemoteDesktopStatus;
use jeopseon::remote_desktop::{self, State};

/// Remote Desktop to this computer, as Windows has it.
#[derive(Default)]
pub struct SystemRemoteDesktop {
    /// Held from reading the settings until what was read is told, so events come in the order they were read.
    turn: Arc<Mutex<()>>,
}

impl RemoteDesktop for SystemRemoteDesktop {
    fn exists(&self) -> bool {
        cfg!(windows)
    }

    fn check(&mut self, sink: Sink<Event>) {
        self.in_turn(move || sink.send(Event::Checked(read())));
    }

    fn turn_on(&mut self, sink: Sink<Event>) {
        self.in_turn(move || {
            let tried = match remote_desktop::enable() {
                Ok(state) => status(state),
                Err(error) => {
                    tracing::warn!(%error, "Remote Desktop could not be turned on");
                    read()
                }
            };
            sink.send(Event::Tried(tried));
        });
    }
}

impl SystemRemoteDesktop {
    /// Runs `work` on a thread of its own, since the firewall and the services answer in their own time, and one at a
    /// time.
    fn in_turn(&self, work: impl FnOnce() + Send + 'static) {
        let turn = Arc::clone(&self.turn);
        thread::spawn(move || {
            let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            work();
        });
    }
}

fn read() -> RemoteDesktopStatus {
    match remote_desktop::state() {
        Ok(state) => status(state),
        Err(error) => {
            tracing::warn!(%error, "whether Remote Desktop is on could not be read");
            RemoteDesktopStatus::Unreadable
        }
    }
}

fn status(state: State) -> RemoteDesktopStatus {
    match state {
        State::Enabled => RemoteDesktopStatus::On,
        State::Disabled => RemoteDesktopStatus::Off,
        State::BlockedByPolicy => RemoteDesktopStatus::HeldOff,
        State::Unsupported => RemoteDesktopStatus::NoHost,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_of_the_system_is_said_in_the_apps_words() {
        assert_eq!(status(State::Enabled), RemoteDesktopStatus::On);
        assert_eq!(status(State::Disabled), RemoteDesktopStatus::Off);
        assert_eq!(status(State::BlockedByPolicy), RemoteDesktopStatus::HeldOff);
        assert_eq!(status(State::Unsupported), RemoteDesktopStatus::NoHost);
    }
}
