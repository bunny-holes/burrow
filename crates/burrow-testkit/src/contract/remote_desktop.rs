//! What the core relies on from every `RemoteDesktop`. Reading only: turning it on changes the computer.

use burrow_app::port::remote_desktop::{Event, RemoteDesktop};
use burrow_domain::RemoteDesktopStatus;

use super::{ears, wait_for};

/// Every check is answered with what it read, and two in a row read the same while nobody changes the settings.
pub fn every_check_is_answered(remote_desktop: &mut dyn RemoteDesktop) -> RemoteDesktopStatus {
    assert!(
        remote_desktop.exists(),
        "the core checks only one that exists"
    );
    let (sink, ears) = ears();
    remote_desktop.check(sink.clone());
    remote_desktop.check(sink);
    let read = || {
        wait_for(&ears, "a check's answer", |event| match event {
            Event::Checked(status) => Some(status),
            Event::Tried(_) => panic!("nothing was asked to turn it on"),
        })
    };

    let first = read();

    assert_eq!(read(), first);
    first
}
