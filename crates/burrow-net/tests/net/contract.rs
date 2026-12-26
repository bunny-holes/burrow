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
fn one_that_is_there_over_tailscale_alone_is_connected_with_nobody_else() {
    transport::one_that_is_there_over_tailscale_alone_is_connected_with_nobody_else(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn one_that_starts_again_listens_on_the_port_it_had() {
    transport::one_that_starts_again_listens_on_the_port_it_had(join);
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

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_clipboard_arrives_on_the_other_end() {
    transport::a_clipboard_arrives_on_the_other_end(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_picture_arrives_whole() {
    transport::a_picture_arrives_whole(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_clipboard_at_the_limit_arrives_whole() {
    transport::a_clipboard_at_the_limit_arrives_whole(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn the_newest_clipboard_arrives_and_none_older_after_it() {
    transport::the_newest_clipboard_arrives_and_none_older_after_it(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_clipboard_too_big_arrives_as_its_size() {
    transport::a_clipboard_too_big_arrives_as_its_size(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_clipboard_does_not_hold_up_messages() {
    transport::a_clipboard_does_not_hold_up_messages(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_clipboard_to_a_closed_connection_is_dropped() {
    transport::a_clipboard_to_a_closed_connection_is_dropped(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_wifi_check_answers_under_its_number_and_loopback_is_no_wifi() {
    transport::a_wifi_check_answers_under_its_number_and_loopback_is_no_wifi(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_clipboard_waits_until_the_other_end_takes_it() {
    transport::a_clipboard_waits_until_the_other_end_takes_it(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn computers_paired_elsewhere_exchange_messages_without_sharing_clipboards() {
    transport::computers_paired_elsewhere_exchange_messages_without_sharing_clipboards(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn no_clipboard_comes_once_they_are_refused_again() {
    transport::no_clipboard_comes_once_they_are_refused_again(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn taking_clipboards_of_a_connection_it_does_not_know_does_nothing() {
    transport::taking_clipboards_of_a_connection_it_does_not_know_does_nothing(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn each_end_of_each_connection_shows_a_code_of_its_own() {
    transport::each_end_of_each_connection_shows_a_code_of_its_own(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn both_ends_hear_whether_the_code_one_shows_was_typed_on_the_other() {
    transport::both_ends_hear_whether_the_code_one_shows_was_typed_on_the_other(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn the_end_that_shows_the_code_hears_the_verdict_before_what_the_other_says_next() {
    transport::the_end_that_shows_the_code_hears_the_verdict_before_what_the_other_says_next(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_code_on_a_connection_it_does_not_know_is_dropped() {
    transport::a_code_on_a_connection_it_does_not_know_is_dropped(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn a_code_has_no_verdict_until_the_end_that_shows_it_expects_one() {
    transport::a_code_has_no_verdict_until_the_end_that_shows_it_expects_one(join);
}

#[test]
#[ignore = "needs UDP sockets on loopback"]
fn expecting_a_code_is_good_for_one() {
    transport::expecting_a_code_is_good_for_one(join);
}
