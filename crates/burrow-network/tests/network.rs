//! The contract of the Network port, on this computer's real network.

#![cfg(any(target_os = "macos", windows))]

use burrow_app::port::store::IdentityKey;
use burrow_network::SystemNetwork;
use burrow_testkit::contract::network;

fn system() -> SystemNetwork {
    SystemNetwork::new(&IdentityKey::new(vec![7; 48]))
}

#[test]
#[ignore = "reads the network this computer is on"]
fn every_start_tells_the_network_first() {
    let on = network::every_start_tells_the_network_first(&mut system());
    // The same id after the app started again.
    assert_eq!(
        network::every_start_tells_the_network_first(&mut system()),
        on
    );
}

#[test]
#[ignore = "reads the network this computer is on"]
fn nothing_is_told_after_a_stop() {
    network::nothing_is_told_after_a_stop(&mut system());
}
