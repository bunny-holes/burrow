//! The keys of the desk window and the actions they run.

use burrow_app::{Msg, Outbox};
use gpui::{App, KeyBinding, Menu, MenuItem, actions};

use crate::app::root::Root;
use crate::app::window::Page;

actions!(
    burrow,
    [
        Quit,
        FocusNext,
        FocusPrevious,
        OpenDesk,
        OpenSettings,
        OpenLog,
        Cancel
    ]
);

/// Binds the keys and puts Quit in the app menu. Quit is a message to the core: GPUI does not end here, since the bin
/// ends it once the core has stopped.
pub(crate) fn bind(cx: &mut App, to_core: Outbox) {
    cx.on_action(move |_: &Quit, _| to_core.send(Msg::Quit));
    cx.on_action(|_: &FocusNext, cx| move_focus_in_active_window(cx, true));
    cx.on_action(|_: &FocusPrevious, cx| move_focus_in_active_window(cx, false));
    cx.on_action(|_: &OpenDesk, cx| open_in_active_window(cx, Page::Desk));
    cx.on_action(|_: &OpenSettings, cx| open_in_active_window(cx, Page::Settings));
    cx.on_action(|_: &OpenLog, cx| open_in_active_window(cx, Page::Log));
    cx.on_action(|_: &Cancel, cx| cancel_in_active_window(cx));
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        // The draft takes both Meta and Ctrl with the digit.
        KeyBinding::new("cmd-1", OpenDesk, None),
        KeyBinding::new("ctrl-1", OpenDesk, None),
        KeyBinding::new("cmd-2", OpenSettings, None),
        KeyBinding::new("ctrl-2", OpenSettings, None),
        KeyBinding::new("cmd-3", OpenLog, None),
        KeyBinding::new("ctrl-3", OpenLog, None),
        KeyBinding::new("escape", Cancel, None),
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

/// Moves the focus in the window the keys went to: in the desk window its root decides, since a dialog there keeps the
/// focus; in another window, the Library's, it goes to the next stop. The action is global because a window with nothing
/// focused has no view on its path to answer it; and it runs a moment later because the window is in use while its
/// action runs.
fn move_focus_in_active_window(cx: &mut App, forward: bool) {
    let Some(window) = cx.active_window() else {
        return;
    };
    cx.defer(move |cx| {
        // The window may have closed in the meantime, and then there is no focus to move.
        if let Some(desk) = window.downcast::<Root>() {
            desk.update(cx, |root, window, cx| root.move_focus(forward, window, cx))
                .ok();
            return;
        }
        window
            .update(cx, |_, window, cx| {
                if forward {
                    window.focus_next(cx);
                } else {
                    window.focus_prev(cx);
                }
            })
            .ok();
    });
}

/// Opens `page` in the desk window the keys went to. The action is global for the same reason as the focus keys: a
/// window with nothing focused has no view on its path to answer it, and the page keys work then too. Another window,
/// the Library's, has no pages, and none is open before the desk window is.
fn open_in_active_window(cx: &mut App, page: Page) {
    let Some(window) = cx
        .active_window()
        .and_then(|window| window.downcast::<Root>())
    else {
        return;
    };
    cx.defer(move |cx| {
        // The window may have closed in the meantime.
        window.update(cx, |root, _, cx| root.open(page, cx)).ok();
    });
}

/// Ends what the desk window the keys went to is in the middle of. The action is global for the same reason as the page
/// keys: a window with nothing focused has no view on its path to answer it.
fn cancel_in_active_window(cx: &mut App) {
    let Some(window) = cx
        .active_window()
        .and_then(|window| window.downcast::<Root>())
    else {
        return;
    };
    cx.defer(move |cx| {
        // The window may have closed in the meantime.
        window.update(cx, |root, _, cx| root.cancel(cx)).ok();
    });
}
