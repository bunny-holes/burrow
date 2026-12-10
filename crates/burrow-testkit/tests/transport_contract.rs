//! The Transport contract, run on the fake: computers that join one `Wire` reach each other by port.

use std::sync::atomic::{AtomicU8, Ordering};

use burrow_domain::Fingerprint;
use burrow_testkit::Wire;
use burrow_testkit::contract::transport::{self, Joined};

/// A new computer on `wire`, with a fingerprint no other in this test run has.
fn join(wire: &Wire) -> Joined {
    static NEXT: AtomicU8 = AtomicU8::new(1);
    let fingerprint = Fingerprint::from_sha256([NEXT.fetch_add(1, Ordering::Relaxed); 32]);
    Joined {
        transport: Box::new(wire.join(fingerprint)),
        fingerprint,
    }
}

#[test]
fn a_dialed_computer_and_the_dialer_learn_each_others_fingerprint() {
    let wire = Wire::new();
    transport::a_dialed_computer_and_the_dialer_learn_each_others_fingerprint(|| join(&wire));
}

#[test]
fn the_keys_are_agreed_post_quantum() {
    let wire = Wire::new();
    transport::the_keys_are_agreed_post_quantum(|| join(&wire));
}

#[test]
fn each_computer_listens_on_its_own_port_in_the_range() {
    let wire = Wire::new();
    transport::each_computer_listens_on_its_own_port_in_the_range(|| join(&wire));
}

#[test]
fn dialing_where_nobody_listens_is_unreachable() {
    let wire = Wire::new();
    transport::dialing_where_nobody_listens_is_unreachable(|| join(&wire));
}

#[test]
fn a_computer_that_stops_is_closed_on_the_other_side() {
    let wire = Wire::new();
    transport::a_computer_that_stops_is_closed_on_the_other_side(|| join(&wire));
}

#[test]
fn a_closed_connection_ends_on_both_sides() {
    let wire = Wire::new();
    transport::a_closed_connection_ends_on_both_sides(|| join(&wire));
}

#[test]
fn closing_a_connection_it_does_not_know_does_nothing() {
    let wire = Wire::new();
    transport::closing_a_connection_it_does_not_know_does_nothing(|| join(&wire));
}

#[test]
fn messages_reach_the_other_computer_in_the_order_sent() {
    let wire = Wire::new();
    transport::messages_reach_the_other_computer_in_the_order_sent(|| join(&wire));
}

#[test]
fn a_message_to_a_connection_it_does_not_know_is_dropped() {
    let wire = Wire::new();
    transport::a_message_to_a_connection_it_does_not_know_is_dropped(|| join(&wire));
}

#[test]
fn stopping_what_never_started_does_nothing() {
    let wire = Wire::new();
    transport::stopping_what_never_started_does_nothing(|| join(&wire));
}

#[test]
fn stopping_twice_does_nothing() {
    let wire = Wire::new();
    transport::stopping_twice_does_nothing(|| join(&wire));
}
