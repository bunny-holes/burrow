//! The Network contract, run on the fake.

use burrow_testkit::build::network;
use burrow_testkit::{FakeNetwork, contract};

#[test]
fn every_start_tells_the_network_first() {
    let told = contract::network::every_start_tells_the_network_first(&mut FakeNetwork::default());

    assert_eq!(told, Some(network(1)));
}

#[test]
fn nothing_is_told_after_a_stop() {
    contract::network::nothing_is_told_after_a_stop(&mut FakeNetwork::default());
}
