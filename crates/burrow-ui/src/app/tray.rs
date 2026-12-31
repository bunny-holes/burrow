//! Burrow's icon in the Mac's menu bar, which stays while the desk window is put away. GPUI has none, so the tray-icon
//! crate makes it.

use std::sync::Arc;

use burrow_app::{Msg, Outbox};
use saseon::{App, Global};
use tray_icon::menu::{self, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::app::closing::close_puts_away;
use crate::app::notifier::bring_desk_forward;
use crate::app::window::{ReturnKeysWindow, shows_another_computer};
use crate::shared::logo::{MARK_SIDE, mark};

/// Keeps the icon in the menu bar: dropping it takes it out.
struct Tray {
    _icon: TrayIcon,
}

impl Global for Tray {}

/// Why there is no icon in the menu bar.
#[derive(Debug, thiserror::Error)]
pub enum TrayError {
    #[error("the menu was not made: {0}")]
    Menu(#[from] menu::Error),
    #[error("the picture was refused: {0}")]
    Picture(#[from] tray_icon::BadIcon),
    #[error("the menu bar took no icon: {0}")]
    MenuBar(#[from] tray_icon::Error),
}

/// What the icon's menu offers, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Open,
    BringPointerBack,
    Quit,
}

impl Item {
    const ALL: [Self; 3] = [Self::Open, Self::BringPointerBack, Self::Quit];

    fn id(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::BringPointerBack => "bring-pointer-back",
            Self::Quit => "quit",
        }
    }

    /// The words of the app menu and the Dock's, where they have the same command.
    fn name(self) -> &'static str {
        match self {
            Self::Open => "Open Burrow",
            Self::BringPointerBack => "Bring the Pointer Back",
            Self::Quit => "Quit Burrow",
        }
    }

    fn of_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.id() == id)
    }
}

/// Puts Burrow's icon in the menu bar, and from then on Close puts the desk away instead of ending Burrow. Without the
/// icon Close ends Burrow as before.
pub fn show_tray(cx: &mut App, to_core: Outbox) -> Result<(), TrayError> {
    let icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu()?))
        .with_tooltip("Burrow")
        .with_icon_templated(Icon::from_rgba(mark(), MARK_SIDE, MARK_SIDE)?)
        // The system keeps where the person moved the icon under this name.
        .with_autosave_name("burrow")
        .build()?;
    cx.set_global(Tray { _icon: icon });
    answer_the_menu(cx, to_core);
    close_puts_away(cx, put_the_desk_away);
    Ok(())
}

/// The desk goes, and the Debug window over it. Other screens and the keys to bring the pointer back stay.
/// Hiding the whole app would take them too, and bring all of them back whenever the app comes forward (#162).
/// With none of them open Burrow steps back, so that the app before it has the keyboard again.
fn put_the_desk_away(cx: &mut App) {
    // The desk is in use while its Close runs.
    cx.defer(|cx| {
        let (stay, go) = cx.windows().into_iter().partition::<Vec<_>, _>(|window| {
            shows_another_computer(*window, cx)
                || saseon::window::view::<ReturnKeysWindow>(*window, cx).is_some()
        });
        for window in go {
            // Fails only when the window closed in the meantime.
            let _ = window.update(cx, |_, window, cx| {
                saseon::window::put_away(window, cx);
            });
        }
        if stay.is_empty() {
            cx.hide();
        }
    });
}

fn menu() -> menu::Result<Menu> {
    let [open, bring_back, quit] =
        Item::ALL.map(|item| MenuItem::with_id(item.id(), item.name(), true, None));
    let items: [&dyn IsMenuItem; 4] = [&open, &bring_back, &PredefinedMenuItem::separator(), &quit];
    Menu::with_items(&items)
}

/// The system calls the handler inside its own menu loop, so a choice goes through a channel to a foreground task.
fn answer_the_menu(cx: &mut App, to_core: Outbox) {
    let (chosen, choices) = async_channel::unbounded();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Some(item) = Item::of_id(event.id().as_ref()) {
            // A send fails only when the task is gone, which is only after the app quit.
            let _ = chosen.try_send(item);
        }
    })));
    cx.spawn(async move |cx| {
        while let Ok(item) = choices.recv().await {
            cx.update(|cx| answer(item, &to_core, cx));
        }
    })
    .detach();
}

fn answer(item: Item, to_core: &Outbox, cx: &mut App) {
    match item {
        Item::Open => bring_desk_forward(cx),
        Item::BringPointerBack => to_core.send(Msg::BringPointerBack),
        Item::Quit => to_core.send(Msg::Quit),
    }
}

#[cfg(test)]
mod tests {
    use burrow_app::mailbox;
    use saseon::TestAppContext;

    use super::*;
    use crate::app::window::open_desk;
    use crate::app::window::tests::no_remote_screens;

    #[test]
    fn every_item_reads_back_from_its_id() {
        for item in Item::ALL {
            assert_eq!(Item::of_id(item.id()), Some(item), "{item:?}");
        }
        assert_eq!(Item::of_id("other"), None);
    }

    #[test]
    fn the_mark_is_an_icon_the_menu_bar_takes() {
        assert!(Icon::from_rgba(mark(), MARK_SIDE, MARK_SIDE).is_ok());
    }

    #[saseon::test]
    fn open_brings_the_desk_forward(cx: &mut TestAppContext) {
        let (to_core, _inbox) = mailbox();
        let _ui = cx.update(|cx| open_desk(cx, to_core.clone(), no_remote_screens()));
        cx.run_until_parked();
        let desk = cx.windows()[0];
        let is_active = |cx: &mut TestAppContext| {
            desk.update(cx, |_, window, _| window.is_window_active())
                .expect("the desk window is open")
        };
        saseon::VisualTestContext::from_window(desk, cx).deactivate_window();
        assert!(!is_active(cx));

        cx.update(|cx| answer(Item::Open, &to_core, cx));
        cx.run_until_parked();

        assert!(is_active(cx));
    }
}
