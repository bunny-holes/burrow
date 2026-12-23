//! Contract shared by the in-memory and desktop clipboards.

use super::ears;
use crate::PATIENCE;
use burrow_app::port::clipboard::{Clipboard, Event};
use burrow_domain::{ClipboardText, Contents, Copied};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

fn start(board: &mut dyn Clipboard) -> Receiver<Event> {
    let (sink, events) = ears();
    board.start(sink).expect("the clipboard is available");
    events
}

fn expect_copy(events: &Receiver<Event>, text: &str) {
    assert_eq!(
        events.recv_timeout(PATIENCE).expect("the copy was heard"),
        Event::Copied(Copied::from_text(text))
    );
}

pub fn a_copy_made_elsewhere_is_told(board: &mut dyn Clipboard, copy: impl Fn(&str)) {
    let events = start(board);
    copy("another program");
    expect_copy(&events, "another program");
}

/// Text for the write the contract makes.
pub fn text_from_another_computer() -> Contents {
    Contents::Text(ClipboardText::new("from another computer").expect("short text"))
}

pub fn what_is_written_is_not_told_back(
    board: &mut dyn Clipboard,
    contents: &Contents,
    check_write: impl Fn(),
) {
    let events = start(board);
    board.write(contents);
    // Give a polling adapter more than two ticks in which to echo a write.
    assert_eq!(
        events.recv_timeout(Duration::from_millis(750)),
        Err(RecvTimeoutError::Timeout)
    );
    check_write();
}

pub fn nothing_is_told_after_stop(board: &mut dyn Clipboard, copy: impl Fn(&str)) {
    let events = start(board);
    board.stop();
    copy("after stopping");
    assert!(events.recv_timeout(Duration::from_millis(750)).is_err());
}

pub fn stopping_twice_does_nothing(board: &mut dyn Clipboard) {
    let _events = start(board);
    board.stop();
    board.stop();
}

pub fn stopping_what_never_started_does_nothing(board: &mut dyn Clipboard) {
    board.stop();
}

pub fn starting_again_stops_first(board: &mut dyn Clipboard, copy: impl Fn(&str)) {
    let old = start(board);
    let current = start(board);
    copy("after restarting");
    expect_copy(&current, "after restarting");
    assert_eq!(
        current.recv_timeout(Duration::from_millis(750)),
        Err(RecvTimeoutError::Timeout)
    );
    assert!(old.try_recv().is_err());
}
