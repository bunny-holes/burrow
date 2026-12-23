//! The keys of the desk window and the actions they run.

use burrow_app::Msg;
#[cfg(target_os = "macos")]
use burrow_domain::InputPermission;
use gpui::{App, KeyBinding, Menu, MenuItem, actions};
use saseon::keys::Cancel;

#[cfg(debug_assertions)]
use crate::app::library::LIBRARY_KEYS;
use crate::app::root::Root;
use crate::app::window::Page;
use crate::pages::desk::PAIRING_DIALOG_KEYS;

actions!(
    burrow,
    [
        Quit,
        BringPointerBack,
        FocusNext,
        FocusPrevious,
        OpenDesk,
        OpenSettings,
        OpenLog
    ]
);

// The panes of System Settings that hold Burrow's permissions. Only macOS asks for them.
#[cfg(target_os = "macos")]
actions!(
    burrow,
    [OpenAccessibilitySettings, OpenInputMonitoringSettings]
);

/// Binds the keys and fills the app menu. Quit is a message to the core: GPUI does not end here, since the bin ends it
/// once the core has stopped.
pub(crate) fn bind(cx: &mut App, to_core: impl Fn(Msg) + Clone + 'static) {
    #[cfg(target_os = "macos")]
    {
        let accessibility = to_core.clone();
        cx.on_action(move |_: &OpenAccessibilitySettings, _| {
            accessibility(Msg::OpenInputSettings(InputPermission::Accessibility));
        });
        let input_monitoring = to_core.clone();
        cx.on_action(move |_: &OpenInputMonitoringSettings, _| {
            input_monitoring(Msg::OpenInputSettings(InputPermission::InputMonitoring));
        });
    }
    let bring_back = to_core.clone();
    cx.on_action(move |_: &BringPointerBack, _| bring_back(Msg::BringPointerBack));
    cx.on_action(move |_: &Quit, _| to_core(Msg::Quit));
    cx.on_action(|_: &FocusNext, cx| move_focus_in_active_window(cx, true));
    cx.on_action(|_: &FocusPrevious, cx| move_focus_in_active_window(cx, false));
    cx.on_action(|_: &OpenDesk, cx| open_in_active_window(cx, Page::Desk));
    cx.on_action(|_: &OpenSettings, cx| open_in_active_window(cx, Page::Settings));
    cx.on_action(|_: &OpenLog, cx| open_in_active_window(cx, Page::Log));
    cx.on_action(|_: &Cancel, cx| cancel_in_active_window(cx));
    cx.bind_keys([
        // In the desk window saseon's root moves the focus, and the pairing dialog, which Burrow draws, keeps it inside
        // by taking the keys first. The Library's window has no such root.
        KeyBinding::new("tab", FocusNext, Some(PAIRING_DIALOG_KEYS)),
        KeyBinding::new("shift-tab", FocusPrevious, Some(PAIRING_DIALOG_KEYS)),
        #[cfg(debug_assertions)]
        KeyBinding::new("tab", FocusNext, Some(LIBRARY_KEYS)),
        #[cfg(debug_assertions)]
        KeyBinding::new("shift-tab", FocusPrevious, Some(LIBRARY_KEYS)),
        // The draft takes both Meta and Ctrl with the digit.
        KeyBinding::new("cmd-1", OpenDesk, None),
        KeyBinding::new("ctrl-1", OpenDesk, None),
        KeyBinding::new("cmd-2", OpenSettings, None),
        KeyBinding::new("ctrl-2", OpenSettings, None),
        KeyBinding::new("cmd-3", OpenLog, None),
        KeyBinding::new("ctrl-3", OpenLog, None),
        // saseon's Cancel, which a dialog of saseon's takes first; the desk window takes it where nothing else does.
        KeyBinding::new("escape", Cancel, None),
    ]);
    // The other systems end the app with the Close control.
    #[cfg(target_os = "macos")]
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus(vec![Menu {
        name: "Burrow".into(),
        items: app_menu_items(),
        disabled: false,
    }]);
    // The Dock's menu is there while another app is in front, which it always is on the computer the pointer went to.
    #[cfg(target_os = "macos")]
    cx.set_dock_menu(vec![bring_pointer_back_item()]);
}

/// Always there, whether the pointer is away or not: one that is here is left where it is.
fn bring_pointer_back_item() -> MenuItem {
    MenuItem::action("Bring the Pointer Back", BringPointerBack)
}

/// The settings panes come first, so the permissions can be checked without finding them on the desk.
#[cfg(target_os = "macos")]
fn app_menu_items() -> Vec<MenuItem> {
    vec![
        bring_pointer_back_item(),
        MenuItem::separator(),
        MenuItem::action("Open Accessibility Settings…", OpenAccessibilitySettings),
        MenuItem::action(
            "Open Input Monitoring Settings…",
            OpenInputMonitoringSettings,
        ),
        MenuItem::separator(),
        MenuItem::action("Quit Burrow", Quit),
    ]
}

#[cfg(not(target_os = "macos"))]
fn app_menu_items() -> Vec<MenuItem> {
    vec![
        bring_pointer_back_item(),
        MenuItem::separator(),
        MenuItem::action("Quit Burrow", Quit),
    ]
}

/// Moves the focus in the window the keys went to: in the desk window, where only the pairing dialog sends these, the
/// dialog keeps it; in another window, the Library's, it goes to the next stop. The action is global because a window
/// with nothing focused has no view on its path to answer it; and it runs a moment later because the window is in use
/// while its action runs.
fn move_focus_in_active_window(cx: &mut App, forward: bool) {
    let Some(window) = cx.active_window() else {
        return;
    };
    let desk = saseon::window::view::<Root>(window, cx);
    cx.defer(move |cx| {
        // The window may have closed in the meantime, and then there is no focus to move.
        if let Some(desk) = desk {
            window
                .update(cx, |_, window, cx| {
                    desk.update(cx, |root, cx| root.move_focus(forward, window, cx));
                })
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
    let Some(desk) = cx
        .active_window()
        .and_then(|window| saseon::window::view::<Root>(window, cx))
    else {
        return;
    };
    cx.defer(move |cx| desk.update(cx, |root, cx| root.open(page, cx)));
}

/// Ends what the desk window the keys went to is in the middle of. The action is global for the same reason as the page
/// keys: a window with nothing focused has no view on its path to answer it.
fn cancel_in_active_window(cx: &mut App) {
    let Some(desk) = cx
        .active_window()
        .and_then(|window| saseon::window::view::<Root>(window, cx))
    else {
        return;
    };
    cx.defer(move |cx| desk.update(cx, Root::cancel));
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use burrow_app::Msg;
    use gpui::{OwnedMenuItem, TestAppContext};

    use super::bind;

    /// Binds the keys with a core that only keeps what it is sent.
    fn bound(cx: &mut TestAppContext) -> Rc<RefCell<Vec<Msg>>> {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let kept = Rc::clone(&sent);
        cx.update(|cx| bind(cx, move |msg| kept.borrow_mut().push(msg)));
        sent
    }

    fn app_menu(cx: &mut TestAppContext) -> Vec<String> {
        let menus = cx.update(|cx| cx.get_menus()).expect("the menus are set");
        assert_eq!(menus.len(), 1, "Burrow has only its app menu");
        menus
            .into_iter()
            .flat_map(|menu| menu.items)
            .map(|item| match item {
                OwnedMenuItem::Action { name, .. } => name,
                OwnedMenuItem::Separator => "---".to_owned(),
                OwnedMenuItem::Submenu(menu) => menu.name.to_string(),
                OwnedMenuItem::SystemMenu(menu) => menu.name.to_string(),
            })
            .collect()
    }

    #[cfg(target_os = "macos")]
    #[gpui::test]
    fn the_app_menu_opens_each_settings_pane(cx: &mut TestAppContext) {
        use burrow_domain::InputPermission;

        use super::{OpenAccessibilitySettings, OpenInputMonitoringSettings};

        let sent = bound(cx);
        assert_eq!(
            app_menu(cx),
            [
                "Bring the Pointer Back",
                "---",
                "Open Accessibility Settings…",
                "Open Input Monitoring Settings…",
                "---",
                "Quit Burrow",
            ]
        );
        cx.update(|cx| {
            cx.dispatch_action(&OpenAccessibilitySettings);
            cx.dispatch_action(&OpenInputMonitoringSettings);
        });
        assert_eq!(
            *sent.borrow(),
            [
                Msg::OpenInputSettings(InputPermission::Accessibility),
                Msg::OpenInputSettings(InputPermission::InputMonitoring),
            ]
        );
    }

    /// The other systems ask for no such permission, so there is no pane to open.
    #[cfg(not(target_os = "macos"))]
    #[gpui::test]
    fn the_app_menu_has_only_the_pointer_and_quit(cx: &mut TestAppContext) {
        let _sent = bound(cx);
        assert_eq!(
            app_menu(cx),
            ["Bring the Pointer Back", "---", "Quit Burrow"]
        );
    }

    #[gpui::test]
    fn the_menu_brings_the_pointer_back(cx: &mut TestAppContext) {
        use super::BringPointerBack;

        let sent = bound(cx);
        cx.update(|cx| cx.dispatch_action(&BringPointerBack));
        assert_eq!(*sent.borrow(), [Msg::BringPointerBack]);
    }
}
