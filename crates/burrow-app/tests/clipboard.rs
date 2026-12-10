use burrow_app::port::clipboard;
use burrow_app::{Changed, Effect, Msg, State, update};
use burrow_domain::Copied;
use burrow_testkit::build::{at, computer, fingerprint};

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
fn copies_and_start_failures_have_no_effect_and_stale_copies_are_dropped() {
    let mut state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    let _ = apply(&mut state, Msg::Started);
    let copied = Msg::from(clipboard::Event::Copied(Copied::from_text("test")));
    for msg in [
        copied.clone(),
        Msg::ClipboardFailed(clipboard::Error::Failed("unavailable".into())),
    ] {
        assert_eq!(apply(&mut state, msg), (Changed::No, vec![]));
    }
    let _ = apply(&mut state, Msg::StopSharing);
    assert_eq!(apply(&mut state, copied), (Changed::No, vec![]));
}
