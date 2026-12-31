//! The root view of the desk window: the window's frame, with the open page in its panel.

use std::mem;

use burrow_app::{Msg, Outbox, Snapshot};
use saseon::{
    AnyElement, AnyWindowHandle, App, AppContext as _, ClickEvent, Context, Entity, IntoElement,
    Render, Subscription, Task, Window,
};

use crate::app::closing::close_desk;
use crate::app::window::{
    DebugWindow, Page, PlacesScreen, RemoteWindows, ReturnKeys, Running, SharingState,
    StartRemoteScreen, ToolbarState, WindowActions, WindowView, open_debug, sharing_state,
    show_return_keys,
};
use crate::pages::debug::DebugScreen;
use crate::pages::desk::{
    DeskScreen, MakeThisAPlace, Notices, OpenRemoteDesktop, PairingScreen, ShowDesk, ShowShelf,
};
use crate::pages::log::{LogState, LogView};
use crate::pages::settings::{SettingsState, SettingsView};

/// Whether the debug window is open. Like the page, it is the `app` layer's own state: the core does not know it.
enum DebugWindowState {
    Closed,
    /// The window is being opened. Dropping the task cancels it.
    Opening {
        _task: Task<()>,
    },
    Open {
        window: AnyWindowHandle,
        /// Hears the window go, whichever way it closes, so the footer's button is not left pressed.
        _released: Subscription,
    },
}

impl DebugWindowState {
    /// Whether the footer's button shows pressed: the window is open or on its way.
    fn is_pressed(&self) -> bool {
        !matches!(self, Self::Closed)
    }
}

/// The window's root. The page it shows is the `app` layer's own state (`design/UI.md`, "Where state lives"): no page
/// owns it and the core does not know it. The debug window, which belongs to this window, is the same.
pub(crate) struct Root {
    desk: Entity<DeskScreen>,
    /// A notice comes whichever page is open, so no page owns it.
    notices: Entity<Notices>,
    /// The pairing dialog comes whichever page is open, so no page owns it either.
    pairing: Entity<PairingScreen>,
    page: Page,
    /// What the toolbar says of sharing, as the core last presented it.
    sharing: SharingState,
    /// Kept whether the debug window is open or not, so it shows the latest facts the moment it opens.
    debug_screen: Entity<DebugScreen>,
    debug: DebugWindowState,
    return_keys: Option<Entity<ReturnKeys>>,
    /// Where this computer is, in the toolbar of every page.
    places: Entity<PlacesScreen>,
    /// The windows with the screens of other computers.
    remotes: Entity<RemoteWindows>,
    to_core: Outbox,
    /// Hear the notice when it is pressed: to the shelf, or to the desk.
    _notice_presses: [Subscription; 2],
    _remote_opened: Subscription,
    _place_asked: Subscription,
}

/// What the root puts together.
pub(crate) struct Parts {
    pub(crate) desk: Entity<DeskScreen>,
    pub(crate) notices: Entity<Notices>,
    pub(crate) pairing: Entity<PairingScreen>,
    pub(crate) places: Entity<PlacesScreen>,
}

impl Root {
    pub(crate) fn new(
        parts: Parts,
        remote_screens: StartRemoteScreen,
        to_core: Outbox,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Parts {
            desk,
            notices,
            pairing,
            places,
        } = parts;
        let notice_presses = [
            cx.subscribe_in(&notices, window, |root, _, _: &ShowShelf, window, cx| {
                root.show_shelf(window, cx);
            }),
            cx.subscribe_in(&notices, window, |root, _, _: &ShowDesk, _, cx| {
                root.open(Page::Desk, cx);
            }),
        ];
        let remote_opened = cx.subscribe(&desk, |root, _, open: &OpenRemoteDesktop, cx| {
            let OpenRemoteDesktop { computer, there } = open.clone();
            root.remotes
                .update(cx, |remotes, cx| remotes.open(computer, there, cx));
        });
        let place_asked =
            cx.subscribe_in(&desk, window, |root, _, _: &MakeThisAPlace, window, cx| {
                root.places.update(cx, |places, cx| {
                    places.ask_about_this_network(window, cx);
                });
            });
        // The debug window belongs to this one: it goes when this window does.
        cx.on_release(Self::close_debug_window).detach();
        Self {
            desk,
            notices,
            pairing,
            page: Page::Desk,
            sharing: SharingState::default(),
            debug_screen: cx.new(|_| DebugScreen::new()),
            debug: DebugWindowState::Closed,
            return_keys: None,
            places,
            remotes: cx.new(|_| RemoteWindows::new(remote_screens)),
            to_core,
            _notice_presses: notice_presses,
            _remote_opened: remote_opened,
            _place_asked: place_asked,
        }
    }

    /// Hands the latest snapshot to the pages, the notices, the pairing dialog, the toolbar, the debug window and the
    /// windows with other screens. The Desk tab's dot follows the shelf, so the root draws again too.
    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        if show_return_keys(snapshot) {
            self.return_keys.get_or_insert_with(|| ReturnKeys::show(cx));
        } else {
            self.return_keys = None;
        }
        self.desk.update(cx, |desk, cx| desk.show(snapshot, cx));
        self.notices
            .update(cx, |notices, cx| notices.show(snapshot, cx));
        self.pairing
            .update(cx, |pairing, cx| pairing.show(snapshot, cx));
        self.places
            .update(cx, |places, cx| places.show(snapshot, cx));
        self.sharing = sharing_state(snapshot);
        self.debug_screen
            .update(cx, |screen, cx| screen.show(snapshot, cx));
        self.remotes.update(cx, |remotes, _| remotes.show(snapshot));
        cx.notify();
    }

    /// Opens the page: from a tab, or from a key that works with the focus anywhere.
    pub(crate) fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == Page::Desk && page != Page::Desk {
            self.desk.update(cx, DeskScreen::cancel_drag);
        }
        self.page = page;
        cx.notify();
    }

    /// Escape ends a drag, or choosing a cell with the Place button. A dialog over the window takes Escape itself.
    pub(crate) fn cancel(&mut self, cx: &mut Context<Self>) {
        self.desk.update(cx, DeskScreen::stop_picking);
    }

    /// The footer's debug button: opens the debug window where this window's screen is, or closes it.
    pub(crate) fn toggle_debug(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match mem::replace(&mut self.debug, DebugWindowState::Closed) {
            DebugWindowState::Closed => {
                let opening = open_debug(
                    window.display(cx).or_else(|| cx.primary_display()),
                    self.debug_screen.clone(),
                    cx,
                );
                self.debug = DebugWindowState::Opening {
                    _task: cx.spawn(async move |root, cx| {
                        let opened = opening.await;
                        root.update(cx, |root, cx| root.debug_window_opened(opened, cx))
                            .ok();
                    }),
                };
            }
            // The press takes back the opening, and dropping the task above has cancelled it.
            DebugWindowState::Opening { .. } => {}
            DebugWindowState::Open { window, _released } => close_window(window, cx),
        }
        cx.notify();
    }

    fn debug_window_opened(
        &mut self,
        opened: saseon::Result<(AnyWindowHandle, Entity<DebugWindow>)>,
        cx: &mut Context<Self>,
    ) {
        self.debug = match opened {
            Ok((window, view)) => DebugWindowState::Open {
                window,
                _released: cx.observe_release(&view, |root, _, cx| {
                    root.debug = DebugWindowState::Closed;
                    cx.notify();
                }),
            },
            Err(_) => DebugWindowState::Closed,
        };
        cx.notify();
    }

    /// The run button was held long enough: what it shows is what it flips, so Stop stops and Start starts.
    fn run_or_stop(&self) {
        self.to_core.send(match self.sharing.running {
            Running::On { .. } => Msg::StopSharing,
            Running::Off => Msg::StartSharing,
        });
    }

    fn close_debug_window(&mut self, cx: &mut App) {
        if let DebugWindowState::Open { window, .. } =
            mem::replace(&mut self.debug, DebugWindowState::Closed)
        {
            close_window(window, cx);
        }
    }

    /// Goes where the news of a computer found nearby is: the Desk page, with the keyboard focus on the shelf. What a
    /// notice and an OS banner point to.
    pub(crate) fn show_shelf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(Page::Desk, cx);
        self.desk.update(cx, |desk, cx| desk.show_shelf(window, cx));
    }

    /// The open page's panel. Settings and Log show what the core has none of yet.
    fn panel(&self) -> AnyElement {
        match self.page {
            Page::Desk => self.desk.clone().into_any_element(),
            // The core knows no setting yet (until `Store`), so the page is drawn empty, not with the draft's values.
            Page::Settings => SettingsView::new(SettingsState::default()).into_any_element(),
            // The core keeps no log yet, so the page is drawn empty, not with the draft's lines.
            Page::Log => LogView::new(LogState::default()).into_any_element(),
        }
    }

    #[cfg(test)]
    pub(crate) fn shelf_is_focused(&self, window: &Window, cx: &saseon::App) -> bool {
        self.desk.read(cx).shelf_is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn card_names(&self, cx: &saseon::App) -> Vec<String> {
        self.desk.read(cx).card_names()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // What stands over the window goes there through saseon, once this frame is drawn.
        let (desk, notices, pairing) = (
            self.desk.clone(),
            self.notices.clone(),
            self.pairing.clone(),
        );
        window.defer(cx, move |window, cx| {
            desk.update(cx, |desk, cx| desk.put_over_window(window, cx));
            notices.update(cx, |notices, cx| notices.put(window, cx));
            pairing.update(cx, |pairing, cx| pairing.put_dialog(window, cx));
        });
        let to_core = self.to_core.clone();
        let toolbar = ToolbarState {
            page: self.page,
            sharing: self.sharing.clone(),
        };
        let actions = WindowActions {
            on_close: Box::new(move |_, _, cx| close_desk(&|msg| to_core.send(msg), cx)),
            on_select_page: Box::new(cx.listener(|root, page: &Page, _, cx| root.open(*page, cx))),
            on_toggle_debug: Box::new(cx.listener(|root, _: &ClickEvent, window, cx| {
                root.toggle_debug(window, cx);
            })),
            on_run: Box::new(cx.listener(|root, (): &(), _, _| root.run_or_stop())),
        };
        WindowView::new(actions, toolbar, self.panel())
            .place(self.places.clone())
            .shelf_waiting(self.desk.read(cx).shelf_waiting())
            .debug_open(self.debug.is_pressed())
    }
}

/// Closes the debug window, unless it has closed itself in the meantime.
fn close_window(window: AnyWindowHandle, cx: &mut App) {
    window
        .update(cx, |_, window, _| window.remove_window())
        .ok();
}
