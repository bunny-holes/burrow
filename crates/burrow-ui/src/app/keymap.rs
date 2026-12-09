//! The keys of the desk window and the actions they run.

use burrow_app::{Msg, Outbox};
use gpui::{App, KeyBinding, Menu, MenuItem, Window, actions};

actions!(burrow, [Quit, FocusNext, FocusPrevious]);

/// Binds the keys and puts Quit in the app menu. Quit is a message to the core: GPUI does not end here, since the bin
/// ends it once the core has stopped.
pub(crate) fn bind(cx: &mut App, to_core: Outbox) {
    cx.on_action(move |_: &Quit, _| to_core.send(Msg::Quit));
    cx.on_action(|_: &FocusNext, cx| in_active_window(cx, Window::focus_next));
    cx.on_action(|_: &FocusPrevious, cx| in_active_window(cx, Window::focus_prev));
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    // The other systems end the app with the Close control.
    #[cfg(target_os = "macos")]
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus(vec![Menu {
        name: "Burrow".into(),
        items: vec![MenuItem::action("Quit Burrow", Quit)],
        disabled: false,
    }]);
}

/// Runs `move_focus` in the window the keys went to. The action is global because a window with nothing focused has no
/// view on its path to answer it; and it runs a moment later because the window is in use while its action runs.
fn in_active_window(cx: &mut App, move_focus: fn(&mut Window, &mut App)) {
    let Some(window) = cx.active_window() else {
        return;
    };
    cx.defer(move |cx| {
        // The window may have closed in the meantime, and then there is no focus to move.
        window
            .update(cx, |_, window, cx| move_focus(window, cx))
            .ok();
    });
}
