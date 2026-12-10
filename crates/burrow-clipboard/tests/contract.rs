//! Manual checks. Run serially with `cargo nextest run -p burrow-clipboard --run-ignored only -j1`.
#![cfg(target_os = "macos")]

use burrow_clipboard::SystemClipboard;
use burrow_testkit::contract::clipboard;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;

fn copy(text: &str) {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit defines the immutable string type for the lifetime of this process.
    assert!(board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }));
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn what_is_written_is_not_told_back() {
    copy("before the Burrow write");
    clipboard::what_is_written_is_not_told_back(&mut SystemClipboard::default(), |expected| {
        // SAFETY: AppKit defines the immutable string type for the lifetime of this process.
        let value =
            NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString });
        assert!(
            value.is_some_and(|value| value.to_string() == expected.as_str()),
            "the queued write must reach the pasteboard"
        );
    });
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn a_copy_made_elsewhere_is_told() {
    clipboard::a_copy_made_elsewhere_is_told(&mut SystemClipboard::default(), copy);
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn starting_again_stops_first() {
    clipboard::starting_again_stops_first(&mut SystemClipboard::default(), copy);
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn nothing_is_told_after_stop() {
    clipboard::nothing_is_told_after_stop(&mut SystemClipboard::default(), copy);
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn stopping_twice_does_nothing() {
    clipboard::stopping_twice_does_nothing(&mut SystemClipboard::default());
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn stopping_what_never_started_does_nothing() {
    clipboard::stopping_what_never_started_does_nothing(&mut SystemClipboard::default());
}
