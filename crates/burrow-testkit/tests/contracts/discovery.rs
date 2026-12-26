//! The Discovery contract, run on the fake: computers on one `NearbyNetwork` share the air.

use burrow_testkit::{NearbyNetwork, contract};

#[test]
fn computers_nearby_hear_each_other() {
    let network = NearbyNetwork::new();
    contract::discovery::computers_nearby_hear_each_other(|| Box::new(network.join()));
}

#[test]
fn a_computer_that_stops_is_lost_nearby() {
    let network = NearbyNetwork::new();
    contract::discovery::a_computer_that_stops_is_lost_nearby(|| Box::new(network.join()));
}

#[test]
fn stopping_what_never_started_does_nothing() {
    let network = NearbyNetwork::new();
    contract::discovery::stopping_what_never_started_does_nothing(|| Box::new(network.join()));
}

#[test]
fn stopping_twice_does_nothing() {
    let network = NearbyNetwork::new();
    contract::discovery::stopping_twice_does_nothing(|| Box::new(network.join()));
}
