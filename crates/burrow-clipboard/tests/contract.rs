//! Manual checks. Run serially with `cargo nextest run -p burrow-clipboard --run-ignored only -j1`.
#![cfg(any(target_os = "macos", windows))]

use burrow_clipboard::SystemClipboard;
use burrow_testkit::contract::clipboard;

#[cfg(target_os = "macos")]
fn copy(text: &str) {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    use objc2_foundation::NSString;
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: AppKit defines the immutable string type for the lifetime of this process.
    assert!(board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }));
}

#[cfg(windows)]
fn copy(text: &str) {
    clipboard_win::set_clipboard_string(text).expect("the manual test can write the clipboard");
}

#[cfg(target_os = "macos")]
fn current_text() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    // SAFETY: AppKit defines the immutable string type for the lifetime of this process.
    NSPasteboard::generalPasteboard()
        .stringForType(unsafe { NSPasteboardTypeString })
        .map(|value| value.to_string())
}

#[cfg(windows)]
fn current_text() -> Option<String> {
    clipboard_win::get_clipboard_string().ok()
}

#[test]
#[ignore = "changes the real clipboard; run by hand"]
fn what_is_written_is_not_told_back() {
    copy("before the Burrow write");
    let text = clipboard::text_from_another_computer();
    clipboard::what_is_written_is_not_told_back(&mut SystemClipboard::default(), &text, || {
        assert!(
            current_text().as_deref() == Some("from another computer"),
            "the queued write must reach the clipboard"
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
