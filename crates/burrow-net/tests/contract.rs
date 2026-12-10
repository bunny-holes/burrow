//! The Transport contract, run on the real QUIC adapter. It needs UDP sockets on loopback, so CI runs it with the
//! ignored tests.

use std::sync::OnceLock;

use burrow_net::{Identity, QuicTransport};
use burrow_testkit::contract::transport::{self, Joined};
use tokio::runtime::{Builder, Runtime};

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime starts")
    })
}

fn join() -> Joined {
    let identity = Identity::generate().expect("an identity is made");
    let fingerprint = identity.fingerprint();
    let transport = QuicTransport::new(identity, runtime().handle().clone());
    Joined {
        transport: Box::new(transport),
        fingerprint,
    }
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_dialed_computer_and_the_dialer_learn_each_others_fingerprint() {
    transport::a_dialed_computer_and_the_dialer_learn_each_others_fingerprint(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn the_keys_are_agreed_post_quantum() {
    transport::the_keys_are_agreed_post_quantum(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn each_computer_listens_on_its_own_port_in_the_range() {
    transport::each_computer_listens_on_its_own_port_in_the_range(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn dialing_where_nobody_listens_is_unreachable() {
    transport::dialing_where_nobody_listens_is_unreachable(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_computer_that_stops_is_closed_on_the_other_side() {
    transport::a_computer_that_stops_is_closed_on_the_other_side(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_closed_connection_ends_on_both_sides() {
    transport::a_closed_connection_ends_on_both_sides(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn closing_a_connection_it_does_not_know_does_nothing() {
    transport::closing_a_connection_it_does_not_know_does_nothing(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn messages_reach_the_other_computer_in_the_order_sent() {
    transport::messages_reach_the_other_computer_in_the_order_sent(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_message_to_a_connection_it_does_not_know_is_dropped() {
    transport::a_message_to_a_connection_it_does_not_know_is_dropped(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn stopping_what_never_started_does_nothing() {
    transport::stopping_what_never_started_does_nothing(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn stopping_twice_does_nothing() {
    transport::stopping_twice_does_nothing(join);
}
