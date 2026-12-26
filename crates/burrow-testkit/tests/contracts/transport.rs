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
fn one_that_is_there_over_tailscale_alone_is_connected_with_nobody_else() {
    let wire = Wire::new();
    transport::one_that_is_there_over_tailscale_alone_is_connected_with_nobody_else(|| join(&wire));
}

#[test]
fn one_that_starts_again_listens_on_the_port_it_had() {
    let wire = Wire::new();
    transport::one_that_starts_again_listens_on_the_port_it_had(|| join(&wire));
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

#[test]
fn a_clipboard_arrives_on_the_other_end() {
    let wire = Wire::new();
    transport::a_clipboard_arrives_on_the_other_end(|| join(&wire));
}

#[test]
fn a_picture_arrives_whole() {
    let wire = Wire::new();
    transport::a_picture_arrives_whole(|| join(&wire));
}

#[test]
fn a_clipboard_at_the_limit_arrives_whole() {
    let wire = Wire::new();
    transport::a_clipboard_at_the_limit_arrives_whole(|| join(&wire));
}

#[test]
fn the_newest_clipboard_arrives_and_none_older_after_it() {
    let wire = Wire::new();
    transport::the_newest_clipboard_arrives_and_none_older_after_it(|| join(&wire));
}

#[test]
fn a_clipboard_too_big_arrives_as_its_size() {
    let wire = Wire::new();
    transport::a_clipboard_too_big_arrives_as_its_size(|| join(&wire));
}

#[test]
fn a_clipboard_does_not_hold_up_messages() {
    let wire = Wire::new();
    transport::a_clipboard_does_not_hold_up_messages(|| join(&wire));
}

#[test]
fn a_clipboard_to_a_closed_connection_is_dropped() {
    let wire = Wire::new();
    transport::a_clipboard_to_a_closed_connection_is_dropped(|| join(&wire));
}

#[test]
fn a_wifi_check_answers_under_its_number_and_loopback_is_no_wifi() {
    let wire = Wire::new();
    transport::a_wifi_check_answers_under_its_number_and_loopback_is_no_wifi(|| join(&wire));
}

#[test]
fn a_clipboard_waits_until_the_other_end_takes_it() {
    let wire = Wire::new();
    transport::a_clipboard_waits_until_the_other_end_takes_it(|| join(&wire));
}

#[test]
fn computers_paired_elsewhere_exchange_messages_without_sharing_clipboards() {
    let wire = Wire::new();
    transport::computers_paired_elsewhere_exchange_messages_without_sharing_clipboards(|| {
        join(&wire)
    });
}

#[test]
fn no_clipboard_comes_once_they_are_refused_again() {
    let wire = Wire::new();
    transport::no_clipboard_comes_once_they_are_refused_again(|| join(&wire));
}

#[test]
fn taking_clipboards_of_a_connection_it_does_not_know_does_nothing() {
    let wire = Wire::new();
    transport::taking_clipboards_of_a_connection_it_does_not_know_does_nothing(|| join(&wire));
}

#[test]
fn each_end_of_each_connection_shows_a_code_of_its_own() {
    let wire = Wire::new();
    transport::each_end_of_each_connection_shows_a_code_of_its_own(|| join(&wire));
}

#[test]
fn both_ends_hear_whether_the_code_one_shows_was_typed_on_the_other() {
    let wire = Wire::new();
    transport::both_ends_hear_whether_the_code_one_shows_was_typed_on_the_other(|| join(&wire));
}

#[test]
fn the_end_that_shows_the_code_hears_the_verdict_before_what_the_other_says_next() {
    let wire = Wire::new();
    transport::the_end_that_shows_the_code_hears_the_verdict_before_what_the_other_says_next(
        || join(&wire),
    );
}

#[test]
fn a_code_on_a_connection_it_does_not_know_is_dropped() {
    let wire = Wire::new();
    transport::a_code_on_a_connection_it_does_not_know_is_dropped(|| join(&wire));
}

#[test]
fn a_code_has_no_verdict_until_the_end_that_shows_it_expects_one() {
    let wire = Wire::new();
    transport::a_code_has_no_verdict_until_the_end_that_shows_it_expects_one(|| join(&wire));
}

#[test]
fn expecting_a_code_is_good_for_one() {
    let wire = Wire::new();
    transport::expecting_a_code_is_good_for_one(|| join(&wire));
}
