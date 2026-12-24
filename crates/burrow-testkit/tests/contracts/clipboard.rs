use burrow_testkit::{FakeClipboard, contract::clipboard};

#[test]
fn a_copy_made_elsewhere_is_told() {
    let mut board = FakeClipboard::default();
    let external = board.clone();
    clipboard::a_copy_made_elsewhere_is_told(&mut board, |text| external.copy(text));
}

#[test]
fn what_is_written_is_not_told_back() {
    let mut board = FakeClipboard::default();
    let external = board.clone();
    let text = clipboard::text_from_another_computer();
    clipboard::what_is_written_is_not_told_back(&mut board, &text, || {
        assert_eq!(external.written(), std::slice::from_ref(&text));
    });
}

#[test]
fn nothing_is_told_after_stop() {
    let mut board = FakeClipboard::default();
    let external = board.clone();
    clipboard::nothing_is_told_after_stop(&mut board, |text| external.copy(text));
}

#[test]
fn stopping_twice_does_nothing() {
    let mut board = FakeClipboard::default();
    clipboard::stopping_twice_does_nothing(&mut board);
}

#[test]
fn stopping_what_never_started_does_nothing() {
    let mut board = FakeClipboard::default();
    clipboard::stopping_what_never_started_does_nothing(&mut board);
}

#[test]
fn starting_again_stops_first() {
    let mut board = FakeClipboard::default();
    let external = board.clone();
    clipboard::starting_again_stops_first(&mut board, |text| external.copy(text));
}
