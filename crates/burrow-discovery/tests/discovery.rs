//! The Discovery contract, run on the real mDNS adapter. It needs a network that carries multicast, so CI runs it
//! with the ignored tests.

use burrow_discovery::MdnsDiscovery;
use burrow_testkit::contract;

#[test]
#[ignore = "needs a network that carries multicast"]
fn computers_nearby_hear_each_other() {
    contract::discovery::computers_nearby_hear_each_other(|| Box::new(MdnsDiscovery::new()));
}

#[test]
#[ignore = "needs a network that carries multicast"]
fn a_computer_that_stops_is_lost_nearby() {
    contract::discovery::a_computer_that_stops_is_lost_nearby(|| Box::new(MdnsDiscovery::new()));
}

#[test]
#[ignore = "needs a network that carries multicast"]
fn stopping_what_never_started_does_nothing() {
    contract::discovery::stopping_what_never_started_does_nothing(
        || Box::new(MdnsDiscovery::new()),
    );
}

#[test]
#[ignore = "needs a network that carries multicast"]
fn stopping_twice_does_nothing() {
    contract::discovery::stopping_twice_does_nothing(|| Box::new(MdnsDiscovery::new()));
}
