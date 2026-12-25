//! Contract suites: the same checks run on a port's fake and on its real adapter, so the fake stays honest.

pub mod clipboard;
pub mod discovery;
pub mod network;
pub mod remote_desktop;
pub mod remote_screen;
pub mod store;
pub mod transport;

use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use burrow_app::port::Sink;

use crate::PATIENCE;

/// A sink and the receiver that hears what is sent to it.
pub(crate) fn ears<E: Send + 'static>() -> (Sink<E>, Receiver<E>) {
    let (sender, ears) = mpsc::channel();
    // The check may have ended and dropped its ears; then nobody needs to hear.
    let sink = Sink::new(move |event| {
        let _ = sender.send(event);
    });
    (sink, ears)
}

/// Waits for the first event `pick` takes, skipping every other one, for at most `PATIENCE`.
pub(crate) fn wait_for<E, T>(ears: &Receiver<E>, what: &str, pick: impl Fn(E) -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match ears.recv_timeout(left) {
            Ok(event) => {
                if let Some(found) = pick(event) {
                    return found;
                }
            }
            Err(error) => panic!("waited {PATIENCE:?} for {what}: {error}"),
        }
    }
}
