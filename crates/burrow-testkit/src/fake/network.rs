use std::sync::Arc;

use burrow_app::port::Sink;
use burrow_app::port::network::{Error, Event, Network};
use burrow_domain::{NetworkId, Tailscale};

use super::Observed;
use crate::build::network;

#[derive(Default)]
struct Record {
    on: Option<NetworkId>,
    /// Between two networks: nothing is told until the test says where this computer arrives.
    between: bool,
    /// How the Tailscale here is. None: this system does not say.
    tailscale: Option<Tailscale>,
    sink: Option<Sink<Event>>,
    refusal: Option<Error>,
}

/// The network as the test sets it. By default this computer is on `build::network(1)` from the start.
#[derive(Clone)]
pub struct FakeNetwork {
    record: Arc<Observed<Record>>,
}

impl Default for FakeNetwork {
    fn default() -> Self {
        Self::on(Some(network(1)))
    }
}

impl FakeNetwork {
    /// This computer is on `network` when the core starts, or on none that can be told.
    pub fn on(network: Option<NetworkId>) -> Self {
        let record = Observed::new();
        record.change(|record: &mut Record| record.on = network);
        Self { record }
    }

    /// Starting fails with `error`, as on a system that does not say which network it is on.
    pub fn refusing(error: Error) -> Self {
        let network = Self::default();
        network.record.change(|record| record.refusal = Some(error));
        network
    }

    /// The network goes away, and which one comes next is not known yet.
    pub fn leave(&self) {
        self.record.change(|record| {
            record.between = true;
            tell(record, Event::Left);
        });
    }

    /// This computer has arrived on `network`, or on none that can be told.
    pub fn arrive(&self, network: Option<NetworkId>) {
        self.record.change(|record| {
            record.between = false;
            record.on = network;
            tell(record, Event::Settled(network));
        });
    }

    /// The Tailscale on this computer goes on, off, or to other addresses.
    pub fn tailscale(&self, tailscale: Tailscale) {
        self.record.change(|record| {
            record.tailscale = Some(tailscale);
            tell(record, Event::Tailscale(tailscale));
        });
    }

    /// Whether the core is told of the network now.
    pub fn is_watched(&self) -> bool {
        self.record.lock().sink.is_some()
    }
}

fn tell(record: &Record, event: Event) {
    if let Some(sink) = &record.sink {
        sink.send(event);
    }
}

impl Network for FakeNetwork {
    fn start(&mut self, sink: Sink<Event>) -> Result<(), Error> {
        self.record.change(|record| {
            if let Some(error) = &record.refusal {
                return Err(error.clone());
            }
            record.sink = Some(sink);
            if let Some(tailscale) = record.tailscale {
                tell(record, Event::Tailscale(tailscale));
            }
            if !record.between {
                tell(record, Event::Settled(record.on));
            }
            Ok(())
        })
    }

    fn stop(&mut self) {
        self.record.change(|record| record.sink = None);
    }
}
