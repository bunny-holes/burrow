//! The Network port over `jeopseon-network` (#135): which network this computer is on, by the router it goes out by.
//!
//! A router's hardware address can place a home on a map, so it goes no further than this crate: the app is told a keyed
//! hash of it, and neither is logged.

#![forbid(unsafe_code)]

mod known;

use std::fmt::Display;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use burrow_app::port::Sink;
use burrow_app::port::network::{Error, Event, Network};
use burrow_app::port::store::IdentityKey;
use jeopseon_network::{self as watched, Watcher};

use crate::known::Naming;

/// Where the listening thread sends what it hears. Emptied on stop, so nothing is sent after it.
type SharedSink = Arc<Mutex<Option<Sink<Event>>>>;

/// The network as macOS and Windows tell it, without any permission. Other systems do not say.
pub struct SystemNetwork {
    naming: Naming,
    running: Option<Running>,
}

/// Dropping the watcher closes its channel, which ends the listening thread.
struct Running {
    sink: SharedSink,
    _watcher: Watcher,
}

impl SystemNetwork {
    /// The ids of the networks follow from `identity`, so they stay the same on this computer and say nothing on another.
    pub fn new(identity: &IdentityKey) -> Self {
        Self {
            naming: Naming::of(identity),
            running: None,
        }
    }
}

impl Network for SystemNetwork {
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error> {
        self.stop();
        let (watcher, events) = Watcher::start().map_err(|error| match error {
            watched::Error::Unsupported => Error::Unsupported,
            error => failed(error),
        })?;
        let sink: SharedSink = Arc::new(Mutex::new(Some(sink)));
        let (listening, naming) = (Arc::clone(&sink), self.naming.clone());
        thread::Builder::new()
            .name("burrow-network".to_owned())
            .spawn(move || listen(&events, &naming, &listening))
            .map_err(failed)?;
        self.running = Some(Running {
            sink,
            _watcher: watcher,
        });
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            *lock(&running.sink) = None;
        }
    }
}

impl Drop for SystemNetwork {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Runs until the watcher stops, which closes `events`.
fn listen(events: &Receiver<watched::Event>, naming: &Naming, sink: &SharedSink) {
    for event in events {
        let event =
            match event {
                watched::Event::Left => Event::Left,
                watched::Event::Settled(router) => Event::Settled(router.map(|router| {
                    naming.network_behind(router.address(), router.hardware_address())
                })),
                _ => {
                    tracing::debug!("the network told something this build does not know");
                    continue;
                }
            };
        if let Some(sink) = lock(sink).as_ref() {
            sink.send(event);
        }
    }
}

fn failed(error: impl Display) -> Error {
    Error::Failed(error.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
