//! What the core needs from the world, one module per port, named after the need and not the mechanism. A port
//! returns at once; any waiting happens inside its adapter.

pub mod airdrop;
pub mod clipboard;
pub mod clock;
pub mod commands;
pub mod discovery;
pub mod input_capture;
pub mod input_emulation;
pub mod network;
pub mod notifier;
pub mod presenter;
pub mod remote;
pub mod remote_desktop;
pub mod remote_screen;
pub mod shown_certificate;
pub mod store;
pub mod transport;
pub mod updates;

use std::sync::Arc;

/// Where a port that produces events sends them. Adapters may call it from their own threads, as often as they like.
pub struct Sink<E>(Arc<dyn Fn(E) + Send + Sync>);

impl<E> Sink<E> {
    pub fn new(send: impl Fn(E) + Send + Sync + 'static) -> Self {
        Self(Arc::new(send))
    }

    pub fn send(&self, event: E) {
        (self.0)(event);
    }
}

impl<E> Clone for Sink<E> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}
