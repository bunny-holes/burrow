//! What Close does to the desk window: puts it away where something brings it back, and ends the app where nothing does.

use burrow_app::{Msg, Outbox};
use gpui::{App, Global};

/// How the desk window is put away. It is there once something can bring the window back.
struct PutAway(fn(&mut App));

impl Global for PutAway {}

/// From now on something brings the window back, so Close calls `put_away` and the core goes on.
#[cfg_attr(
    not(any(target_os = "macos", test)),
    expect(
        dead_code,
        reason = "only the Mac has a tray; built everywhere so every OS checks it"
    )
)]
pub(crate) fn close_puts_away(cx: &mut App, put_away: fn(&mut App)) {
    cx.set_global(PutAway(put_away));
}

/// The desk window's Close.
pub(crate) fn close_desk(to_core: &Outbox, cx: &mut App) {
    match cx.try_global::<PutAway>() {
        Some(&PutAway(put_away)) => put_away(cx),
        // A window with no way back is the end of the app.
        None => to_core.send(Msg::Quit),
    }
}
