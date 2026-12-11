use burrow_app::port::clipboard;
use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Peer};
use burrow_app::{Changed, Effect, Msg, State, update};
use burrow_domain::{Cell, ClipboardText, Copied, Notice, NoticeKind, Placed, WindowFocus};
use burrow_testkit::build::{at, computer, computer_with_fingerprint, fingerprint};

fn apply(state: &mut State, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(1), msg, &mut effects);
    (changed, effects)
}

#[test]
fn clipboard_watching_follows_sharing_until_quit() {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    for (msg, expected) in [
        (Msg::Started, Effect::StartClipboard),
        (Msg::StopSharing, Effect::StopClipboard),
        (Msg::StartSharing, Effect::StartClipboard),
        (Msg::Quit, Effect::StopClipboard),
    ] {
        assert!(apply(&mut state, msg).1.contains(&expected));
    }
}

#[test]
fn a_clipboard_start_failure_has_no_effect() {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    let _ = apply(&mut state, Msg::Started);
    let failure = Msg::ClipboardFailed(clipboard::Error::Failed("unavailable".into()));
    assert_eq!(apply(&mut state, failure), (Changed::No, vec![]));
}

fn desk(placed: &[u8], connected: &[u8]) -> State {
    let mut state = State::new(computer_with_fingerprint(5, "studio"), fingerprint(5));
    let _ = apply(&mut state, Msg::Started);
    let kept = placed
        .iter()
        .zip([1, 3])
        .map(|(&peer, column)| Placed {
            computer: computer_with_fingerprint(peer, "other"),
            cell: Cell::new(column, 1).expect("on the board"),
        })
        .collect();
    let _ = apply(&mut state, Msg::DeskRecalled(Ok(kept)));
    for &peer in connected {
        let _ = apply(
            &mut state,
            Msg::Connected {
                connection: connection(peer),
                peer: Peer {
                    fingerprint: fingerprint(peer),
                    key_exchange: KeyExchange::PostQuantum,
                },
                address: ([192, 168, 0, peer], 24800).into(),
                direction: Direction::Dialed,
            },
        );
    }
    state
}

fn connection(peer: u8) -> ConnectionId {
    ConnectionId::new(u64::from(peer))
}

fn send(peer: u8, copied: Copied) -> Effect {
    Effect::SendClipboard {
        connection: connection(peer),
        copied,
    }
}

fn received(copied: Copied) -> Msg {
    Msg::ClipboardReceived {
        connection: connection(8),
        copied,
    }
}

fn too_big() -> Copied {
    Copied::TooBig { bytes: 1_048_577 }
}

fn notice() -> Notice {
    Notice {
        kind: NoticeKind::ClipboardTooBig,
        computer: computer_with_fingerprint(8, "other"),
    }
}

#[test]
fn a_copy_goes_to_every_connected_computer_on_the_desk() {
    let mut state = desk(&[8, 9], &[8, 9]);
    let copy = Copied::from_text("hello");
    assert_eq!(
        apply(&mut state, clipboard::Event::Copied(copy.clone()).into()),
        (Changed::No, vec![send(8, copy.clone()), send(9, copy)])
    );
}

#[test]
fn a_copy_does_not_go_to_a_connected_computer_off_the_desk() {
    let mut state = desk(&[8, 7], &[8, 9]);
    let copy = Copied::from_text("hello");
    assert_eq!(
        apply(&mut state, Msg::Copied(copy.clone())),
        (Changed::No, vec![send(8, copy)])
    );
}

#[test]
fn a_copy_too_big_goes_as_its_size() {
    assert_eq!(
        apply(&mut desk(&[8], &[8]), Msg::Copied(too_big())),
        (Changed::No, vec![send(8, too_big())])
    );
}

#[test]
fn a_copy_with_nobody_connected_goes_nowhere() {
    assert_eq!(
        apply(
            &mut desk(&[8], &[]),
            Msg::Copied(Copied::from_text("hello"))
        ),
        (Changed::No, vec![])
    );
}

#[test]
fn a_copy_while_sharing_is_stopped_goes_nowhere() {
    let mut state = desk(&[8], &[8]);
    let _ = apply(&mut state, Msg::StopSharing);
    assert_eq!(
        apply(&mut state, Msg::Copied(Copied::from_text("hello"))),
        (Changed::No, vec![])
    );
}

#[test]
fn text_from_a_computer_on_the_desk_is_written_here() {
    let text = ClipboardText::new("hello").expect("short text");
    assert_eq!(
        apply(&mut desk(&[8], &[8]), received(Copied::Text(text.clone()))),
        (Changed::No, vec![Effect::WriteClipboard(text)])
    );
}

#[test]
fn text_from_a_connection_off_the_desk_is_not_written() {
    for copy in [Copied::from_text("hello"), too_big()] {
        assert_eq!(
            apply(&mut desk(&[], &[8]), received(copy)),
            (Changed::No, vec![])
        );
    }
}

#[test]
fn a_clipboard_too_big_from_the_desk_is_announced_in_the_window_while_it_is_active() {
    let mut state = desk(&[8], &[8]);
    let _ = apply(&mut state, Msg::WindowFocus(WindowFocus::Active));
    let mut effects = Vec::new();
    assert_eq!(
        update(&mut state, at(10), received(too_big()), &mut effects),
        Changed::Yes
    );
    assert_eq!(effects, []);
    assert_eq!(
        state.snapshot().notice.expect("in-window notice").notice,
        notice()
    );
}

#[test]
fn a_clipboard_too_big_is_an_os_notification_while_the_window_is_inactive() {
    let mut state = desk(&[8], &[8]);
    let mut effects = Vec::new();
    assert_eq!(
        update(&mut state, at(10), received(too_big()), &mut effects),
        Changed::No
    );
    assert_eq!(effects, [Effect::Notify(notice())]);
    assert!(state.snapshot().notice.is_none());
}

#[test]
fn a_clipboard_too_big_right_after_starting_is_still_announced() {
    assert_eq!(
        apply(&mut desk(&[8], &[8]), received(too_big())),
        (Changed::No, vec![Effect::Notify(notice())])
    );
}
