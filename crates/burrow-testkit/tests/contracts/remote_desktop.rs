//! The `RemoteDesktop` contract on the fake, and what the fake adds: the test sets what it reads.

use std::sync::mpsc;

use burrow_app::port::Sink;
use burrow_app::port::remote_desktop::{Event, RemoteDesktop};
use burrow_domain::RemoteDesktopStatus::{self, HeldOff, NoHost, Off, On, Unreadable};
use burrow_testkit::{FakeRemoteDesktop, contract};

fn turned_on(from: RemoteDesktopStatus) -> Event {
    let (sent, heard) = mpsc::channel();
    let sink = Sink::new(move |event| sent.send(event).expect("the test is listening"));
    FakeRemoteDesktop::set_to(from).turn_on(sink);
    heard.recv().expect("one answer")
}

#[test]
fn every_check_is_answered() {
    for status in [On, Off, HeldOff, NoHost, Unreadable] {
        let mut fake = FakeRemoteDesktop::set_to(status);

        assert_eq!(
            contract::remote_desktop::every_check_is_answered(&mut fake),
            status
        );
    }
}

#[test]
fn only_what_is_off_is_turned_on() {
    assert_eq!(turned_on(Off), Event::Tried(On));
    for status in [On, HeldOff, NoHost, Unreadable] {
        assert_eq!(turned_on(status), Event::Tried(status));
    }
}
