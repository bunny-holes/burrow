//! What the core relies on from every `Network`, on a computer that stays where it is.

use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use burrow_app::port::network::{Event, Network};
use burrow_domain::NetworkId;

use super::{ears, wait_for};

/// Long enough for what is on its way to come.
const A_MOMENT: Duration = Duration::from_millis(200);

/// Each start tells the network this computer is on, and the same one while it stays there. Returns it.
pub fn every_start_tells_the_network(network: &mut dyn Network) -> Option<NetworkId> {
    let mut start = || {
        let (sink, ears) = ears();
        network.start(sink).expect("this system tells its network");
        let on = wait_for(&ears, "the network", |event| match event {
            Event::Settled(on) => Some(on),
            Event::Tailscale(_) => None,
            Event::Left => panic!("this computer stays where it is"),
        });
        network.stop();
        on
    };

    let first = start();

    assert_eq!(start(), first, "a network keeps its id between starts");
    first
}

/// Once it is stopped nothing reaches the sink, and stopping again does nothing.
pub fn nothing_is_told_after_a_stop(network: &mut dyn Network) {
    let (sink, ears) = ears();
    network.start(sink).expect("this system tells its network");
    network.stop();
    network.stop();
    // What was told before the stop is still there.
    while ears.try_recv().is_ok() {}

    let told = ears.recv_timeout(A_MOMENT);

    assert!(
        matches!(
            told,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected)
        ),
        "{told:?}"
    );
}
