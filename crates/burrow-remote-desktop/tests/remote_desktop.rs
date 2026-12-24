//! The `RemoteDesktop` contract on this computer's own settings, which it only reads.
#![cfg(windows)]

use burrow_domain::RemoteDesktopStatus;
use burrow_remote_desktop::SystemRemoteDesktop;
use burrow_testkit::contract::remote_desktop;

#[test]
#[ignore = "reads this computer's own Remote Desktop settings"]
fn every_check_is_answered() {
    let status = remote_desktop::every_check_is_answered(&mut SystemRemoteDesktop::default());

    assert_ne!(status, RemoteDesktopStatus::Unreadable);
}
