use burrow_app::port::clipboard;
use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Pairing, Peer};
use burrow_app::{Changed, ClipboardSize, Effect, LastClipboard, Msg, State, update};
use burrow_domain::{
    Arranger, Cell, ClipboardImage, ClipboardText, Contents, Copied, Notice, NoticeKind, Placed,
    WindowFocus,
};
use burrow_testkit::build::{
    accepted_on, at, come_home, computer, computer_with_fingerprint, fingerprint, pairing_code, png,
};

fn apply(state: &mut State, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(1), msg, &mut effects);
    (changed, effects)
}

#[test]
fn clipboard_watching_follows_sharing_at_a_place_until_quit() {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    let started = apply(&mut state, Msg::Started).1;
    assert!(
        !started.contains(&Effect::StartClipboard),
        "at no place yet: {started:?}"
    );
    let [places, network] = come_home(Vec::new());
    let _ = apply(&mut state, places);
    for (msg, expected) in [
        (network, Effect::StartClipboard),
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
            arranger: Arranger::ThisComputer,
        })
        .collect();
    for msg in come_home(kept) {
        let _ = apply(&mut state, msg);
    }
    for &peer in connected {
        let _ = apply(
            &mut state,
            Msg::Connected {
                connection: connection(peer),
                peer: Peer {
                    fingerprint: fingerprint(peer),
                    key_exchange: KeyExchange::PostQuantum,
                    code: pairing_code(0),
                },
                address: ([192, 168, 0, peer], 24800).into(),
                direction: Direction::Dialed,
            },
        );
        if placed.contains(&peer) {
            let _ = apply(&mut state, accepted_on(connection(peer)));
        }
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
    Notice::of(
        NoticeKind::ClipboardTooBig,
        computer_with_fingerprint(8, "other"),
    )
}

#[test]
fn a_copy_goes_to_every_connected_computer_on_the_desk() {
    let mut state = desk(&[8, 9], &[8, 9]);
    let copy = Copied::from_text("hello");
    assert_eq!(
        apply(&mut state, clipboard::Event::Copied(copy.clone()).into()),
        (Changed::Yes, vec![send(8, copy.clone()), send(9, copy)])
    );
}

#[test]
fn a_copy_does_not_go_to_a_connected_computer_off_the_desk() {
    let mut state = desk(&[8, 7], &[8, 9]);
    let copy = Copied::from_text("hello");
    assert_eq!(
        apply(&mut state, Msg::Copied(copy.clone())),
        (Changed::Yes, vec![send(8, copy)])
    );
}

#[test]
fn a_copy_too_big_goes_as_its_size() {
    assert_eq!(
        apply(&mut desk(&[8], &[8]), Msg::Copied(too_big())),
        (Changed::Yes, vec![send(8, too_big())])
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
    let text = Contents::Text(ClipboardText::new("hello").expect("short text"));
    assert_eq!(
        apply(&mut desk(&[8], &[8]), received(Copied::Whole(text.clone()))),
        (Changed::Yes, vec![Effect::WriteClipboard(text)])
    );
}

#[test]
fn a_picture_goes_to_the_desk_and_one_from_it_is_written_here() {
    let picture = Contents::Image(ClipboardImage::from_png(png(4, 3)).expect("a small picture"));
    let copied = Copied::Whole(picture.clone());
    let bytes = picture.bytes();
    let mut state = desk(&[8], &[8]);

    assert_eq!(
        apply(&mut state, Msg::Copied(copied.clone())),
        (Changed::Yes, vec![send(8, copied.clone())])
    );
    assert_eq!(
        apply(&mut state, received(copied)),
        (Changed::Yes, vec![Effect::WriteClipboard(picture)])
    );
    assert_eq!(
        state.snapshot().last_clipboard.expect("it crossed").size,
        ClipboardSize::Image { bytes }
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
        Changed::Yes
    );
    assert_eq!(effects, [Effect::Notify(notice())]);
    assert!(state.snapshot().notice.is_none());
}

#[test]
fn a_clipboard_too_big_right_after_starting_is_still_announced() {
    assert_eq!(
        apply(&mut desk(&[8], &[8]), received(too_big())),
        (Changed::Yes, vec![Effect::Notify(notice())])
    );
}

#[test]
fn a_copy_sent_to_the_desk_is_the_last_clipboard() {
    let mut state = desk(&[8], &[8]);
    let msg = Msg::Copied(Copied::from_text("한"));
    assert_eq!(apply(&mut state, msg.clone()).0, Changed::Yes);
    assert_eq!(
        state.snapshot().last_clipboard,
        Some(LastClipboard {
            from: computer_with_fingerprint(5, "studio"),
            size: ClipboardSize::Text { bytes: 3 },
        })
    );
    // The next copy still travels, even when its visible facts are identical.
    assert_eq!(
        apply(&mut state, msg),
        (Changed::No, vec![send(8, Copied::from_text("한"))])
    );
    assert_eq!(apply(&mut state, Msg::Copied(too_big())).0, Changed::Yes);
    assert_eq!(
        state.snapshot().last_clipboard,
        Some(LastClipboard {
            from: computer_with_fingerprint(5, "studio"),
            size: ClipboardSize::TooBig { bytes: 1_048_577 },
        })
    );
}

#[test]
fn a_copy_sent_nowhere_is_not_the_last_clipboard() {
    let mut state = desk(&[8], &[8]);
    let _ = apply(&mut state, received(Copied::from_text("last")));
    let previous = state
        .snapshot()
        .last_clipboard
        .expect("a trusted copy crossed");
    let _ = apply(&mut state, Msg::ConnectionClosed(connection(8)));
    assert_eq!(apply(&mut state, Msg::Copied(too_big())).0, Changed::No);
    assert_eq!(state.snapshot().last_clipboard, Some(previous));
}

#[test]
fn text_from_the_desk_is_the_last_clipboard() {
    let mut state = desk(&[8], &[8]);
    let _ = apply(&mut state, Msg::Copied(Copied::from_text("old")));
    assert_eq!(
        apply(&mut state, received(Copied::from_text("new"))).0,
        Changed::Yes
    );
    assert_eq!(
        state.snapshot().last_clipboard,
        Some(LastClipboard {
            from: computer_with_fingerprint(8, "other"),
            size: ClipboardSize::Text { bytes: 3 },
        })
    );
}

#[test]
fn a_clipboard_too_big_from_the_desk_is_the_last_clipboard_by_its_size() {
    let mut state = desk(&[8], &[8]);
    assert_eq!(apply(&mut state, received(too_big())).0, Changed::Yes);
    assert_eq!(
        state.snapshot().last_clipboard,
        Some(LastClipboard {
            from: computer_with_fingerprint(8, "other"),
            size: ClipboardSize::TooBig { bytes: 1_048_577 },
        })
    );
}

#[test]
fn a_clipboard_from_off_the_desk_is_not_the_last_clipboard() {
    let mut state = desk(&[9], &[8, 9]);
    let _ = apply(&mut state, Msg::Copied(Copied::from_text("last")));
    let previous = state
        .snapshot()
        .last_clipboard
        .expect("a local copy crossed");
    for copy in [Copied::from_text("ignored"), too_big()] {
        assert_eq!(apply(&mut state, received(copy)).0, Changed::No);
        assert_eq!(state.snapshot().last_clipboard.as_ref(), Some(&previous));
    }
}

#[test]
fn stopping_sharing_keeps_the_last_clipboard() {
    let mut state = desk(&[8], &[8]);
    let _ = apply(&mut state, received(Copied::from_text("last")));
    let previous = state
        .snapshot()
        .last_clipboard
        .expect("a trusted copy crossed");
    let _ = apply(&mut state, Msg::StopSharing);
    assert_eq!(state.snapshot().last_clipboard, Some(previous));
}

/// What the transport is told of which connections are paired.
fn told(effects: Vec<Effect>) -> Vec<Effect> {
    effects
        .into_iter()
        .filter(|effect| matches!(effect, Effect::SetPairing { .. }))
        .collect()
}

fn stands(number: u64, peer: u8, direction: Direction) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(number),
        peer: Peer {
            fingerprint: fingerprint(peer),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(0),
        },
        address: ([192, 168, 0, peer], 24800).into(),
        direction,
    }
}

#[test]
fn clipboards_are_taken_from_a_computer_only_while_it_is_paired() {
    let mut state = desk(&[8], &[]);
    let one = ConnectionId::new(1);

    let connected = apply(&mut state, stands(1, 8, Direction::Dialed)).1;
    assert_eq!(told(connected), [], "on the desk, but not paired yet");
    let paired = apply(&mut state, accepted_on(one)).1;
    assert_eq!(
        told(paired),
        [Effect::SetPairing {
            connection: one,
            pairing: Pairing::OnDesk,
        }]
    );
    let again = apply(&mut state, accepted_on(one)).1;
    assert_eq!(told(again), [], "said once");

    let ended = apply(
        &mut state,
        Msg::UndoPlace(computer_with_fingerprint(8, "other").id),
    );
    assert_eq!(
        told(ended.1),
        [Effect::SetPairing {
            connection: one,
            pairing: Pairing::Unpaired,
        }]
    );
}

#[test]
fn clipboards_are_taken_on_the_connection_that_replaces_a_paired_one() {
    let mut state = desk(&[8], &[]);
    let _ = apply(&mut state, stands(1, 8, Direction::Accepted));
    let _ = apply(&mut state, accepted_on(ConnectionId::new(1)));

    // This computer is 5 and the other 8, so of the two the one this computer dialed is kept.
    let replaced = apply(&mut state, stands(2, 8, Direction::Dialed)).1;
    assert_eq!(told(replaced), [], "not paired on it yet");
    let paired = apply(&mut state, accepted_on(ConnectionId::new(2))).1;

    assert_eq!(
        told(paired),
        [Effect::SetPairing {
            connection: ConnectionId::new(2),
            pairing: Pairing::OnDesk,
        }]
    );
}
