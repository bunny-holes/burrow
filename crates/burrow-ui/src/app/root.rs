//! The root view of the desk window: the window's frame, with the open page in its panel.

use std::mem;

use burrow_app::{Msg, Outbox, Snapshot};
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FocusHandle, IntoElement,
    Pixels, Point, Render, Subscription, Task, Window, WindowHandle,
};

use crate::app::window::{
    DebugWindow, HINT_FOR, HOLD, Held, HeldFrom, LettingGo, Page, PointerWindow, RunActions,
    RunLook, Running, SharingState, ToolbarState, WindowActions, WindowView, held_share,
    open_debug, open_pointer, sharing_state,
};
use crate::pages::debug::DebugScreen;
use crate::pages::desk::{DeskScreen, NoticeScreen, PairingScreen, ShowDesk, ShowShelf};
use crate::pages::log::{LogState, LogView};
use crate::pages::pointer::PointerScreen;
use crate::pages::settings::{SettingsState, SettingsView};

/// Whether the debug window is open. Like the page, it is the `app` layer's own state: the core does not know it.
enum DebugWindowState {
    Closed,
    /// The window is being opened. Dropping the task cancels it.
    Opening {
        _task: Task<()>,
    },
    Open {
        window: WindowHandle<DebugWindow>,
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

/// Whether the pointer window is open. It follows the snapshot, not the user: it is open while the mouse and keyboard
/// are away from their own computer, whichever way they went.
enum PointerWindowState {
    Closed,
    /// The window is being opened. Dropping the task cancels it.
    Opening {
        _task: Task<()>,
    },
    Open {
        window: WindowHandle<PointerWindow>,
        /// Hears the window go, should the system close it, so the next change of control opens it again.
        _released: Subscription,
    },
}

/// What the run button is in the middle of: the draft's `Hold` button state and `AppWindow`'s `holdHint`. Dropping a task
/// cancels it, so ending a hold or a hint is dropping its timer.
#[derive(Default)]
struct RunHold {
    held: Option<Held>,
    /// Fires once the button has been held for `HOLD`.
    hold_timer: Option<Task<()>>,
    /// Where the pointer is on the button, in window coordinates, for the ring.
    pointer: Option<Point<Pixels>>,
    /// The number of the last hold that ended early, until `HINT_FOR` has passed.
    hint: Option<u64>,
    hint_timer: Option<Task<()>>,
    letting_go: Option<LettingGo>,
    /// Holds that ended early so far: each gets its own number, so its motion starts over.
    short_holds: u64,
}

impl RunHold {
    fn look(&self) -> RunLook {
        RunLook {
            held: self.held,
            pointer: self.pointer,
            hint: self.hint,
            letting_go: self.letting_go,
        }
    }
}

/// The window's root. The page it shows is the `app` layer's own state (`design/UI.md`, "Where state lives"): no page
/// owns it and the core does not know it. The debug window, which belongs to this window, is the same.
pub(crate) struct Root {
    desk: Entity<DeskScreen>,
    /// The notice floats over the panel whichever page is open, so no page owns it.
    notice: Entity<NoticeScreen>,
    /// The pairing dialog stands over the whole window whichever page is open, so no page owns it either.
    pairing: Entity<PairingScreen>,
    page: Page,
    /// What the toolbar says of sharing, as the core last presented it.
    sharing: SharingState,
    /// Kept whether the debug window is open or not, so it shows the latest facts the moment it opens.
    debug_screen: Entity<DebugScreen>,
    debug: DebugWindowState,
    /// Kept whether the pointer window is open or not, so it opens with what it is to say.
    pointer_screen: Entity<PointerScreen>,
    pointer: PointerWindowState,
    run: RunHold,
    /// The run button's focus: when it goes, a hold in progress ends.
    run_focus: FocusHandle,
    to_core: Outbox,
    /// Hear the notice when it is pressed: to the shelf, or to the desk.
    _notice_presses: [Subscription; 2],
    _run_blur: Subscription,
}

impl Root {
    pub(crate) fn new(
        desk: Entity<DeskScreen>,
        notice: Entity<NoticeScreen>,
        pairing: Entity<PairingScreen>,
        to_core: Outbox,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let notice_presses = [
            cx.subscribe_in(&notice, window, |root, _, _: &ShowShelf, window, cx| {
                root.show_shelf(window, cx);
            }),
            cx.subscribe_in(&notice, window, |root, _, _: &ShowDesk, _, cx| {
                root.open(Page::Desk, cx);
            }),
        ];
        // The debug and pointer windows belong to this one: they go when this window does.
        cx.on_release(Self::close_debug_window).detach();
        cx.on_release(Self::close_pointer_window).detach();
        let run_focus = cx.focus_handle();
        let run_blur = cx.on_blur(&run_focus, window, |root, _, cx| root.let_go(cx));
        Self {
            desk,
            notice,
            pairing,
            page: Page::Desk,
            sharing: SharingState::default(),
            debug_screen: cx.new(|_| DebugScreen::new()),
            debug: DebugWindowState::Closed,
            pointer_screen: cx.new(|_| PointerScreen::new(to_core.clone())),
            pointer: PointerWindowState::Closed,
            run: RunHold::default(),
            run_focus,
            to_core,
            _notice_presses: notice_presses,
            _run_blur: run_blur,
        }
    }

    /// Hands the latest snapshot to the pages, the notice, the pairing dialog, the toolbar and the debug window. The Desk
    /// tab's dot follows the shelf, so the root draws again too.
    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.desk.update(cx, |desk, cx| desk.show(snapshot, cx));
        self.notice
            .update(cx, |notice, cx| notice.show(snapshot, cx));
        self.pairing
            .update(cx, |pairing, cx| pairing.show(snapshot, cx));
        self.sharing = sharing_state(snapshot);
        self.debug_screen
            .update(cx, |screen, cx| screen.show(snapshot, cx));
        self.pointer_screen
            .update(cx, |screen, cx| screen.show(snapshot, cx));
        self.follow_pointer(cx);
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

    /// Escape declines a computer that asks to pair, as the dialog's Decline does, and answers Remove's question as
    /// Cancel does; with no dialog it ends a drag or choosing a cell with the Place button.
    pub(crate) fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.pairing.read(cx).is_open() {
            self.pairing.update(cx, PairingScreen::decline);
            return;
        }
        if self.desk.read(cx).is_asking() {
            self.desk.update(cx, DeskScreen::stop_asking);
            return;
        }
        self.desk.update(cx, DeskScreen::stop_picking);
    }

    /// Tab and Shift-Tab: the focus goes to the next stop, or while the pairing dialog is open, stays inside it.
    pub(crate) fn move_focus(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pairing.read(cx).is_open() {
            self.pairing
                .update(cx, |pairing, cx| pairing.move_focus(forward, window, cx));
        } else if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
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

    /// Opens the pointer window when the mouse and keyboard went away, and closes it when they came back.
    fn follow_pointer(&mut self, cx: &mut Context<Self>) {
        let wanted = self.pointer_screen.read(cx).wanted();
        match (&self.pointer, wanted) {
            (PointerWindowState::Closed, true) => {
                let opening = open_pointer(self.pointer_screen.clone(), cx);
                self.pointer = PointerWindowState::Opening {
                    _task: cx.spawn(async move |root, cx| {
                        let opened = opening.await;
                        root.update(cx, |root, cx| root.pointer_window_opened(opened, cx))
                            .ok();
                    }),
                };
            }
            // Dropping the task cancels the opening.
            (PointerWindowState::Opening { .. }, false) => {
                self.pointer = PointerWindowState::Closed;
            }
            (PointerWindowState::Open { .. }, false) => self.close_pointer_window(cx),
            (PointerWindowState::Closed, false)
            | (PointerWindowState::Opening { .. } | PointerWindowState::Open { .. }, true) => {}
        }
    }

    fn pointer_window_opened(
        &mut self,
        opened: gpui::Result<WindowHandle<PointerWindow>>,
        cx: &mut Context<Self>,
    ) {
        self.pointer = match opened.and_then(|window| Ok((window, window.entity(cx)?))) {
            Ok((window, view)) => PointerWindowState::Open {
                window,
                _released: cx.observe_release(&view, |root, _, cx| {
                    root.pointer = PointerWindowState::Closed;
                    cx.notify();
                }),
            },
            Err(_) => PointerWindowState::Closed,
        };
        // Control may have come back while the window opened.
        self.follow_pointer(cx);
    }

    fn close_pointer_window(&mut self, cx: &mut App) {
        if let PointerWindowState::Open { window, .. } =
            mem::replace(&mut self.pointer, PointerWindowState::Closed)
        {
            close_window(window, cx);
        }
    }

    fn debug_window_opened(
        &mut self,
        opened: gpui::Result<WindowHandle<DebugWindow>>,
        cx: &mut Context<Self>,
    ) {
        self.debug = match opened.and_then(|window| Ok((window, window.entity(cx)?))) {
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

    /// The run button was pressed: starts the hold, unless one is going. When `HOLD` has passed, it acts.
    fn press(&mut self, from: HeldFrom, cx: &mut Context<Self>) {
        if self.run.held.is_some() {
            return;
        }
        self.run.letting_go = None;
        self.run.held = Some(Held {
            from,
            since: cx.background_executor().now(),
        });
        self.run.hold_timer = Some(cx.spawn(async move |root, cx| {
            cx.background_executor().timer(HOLD).await;
            root.update(cx, Self::held_long_enough).ok();
        }));
        cx.notify();
    }

    /// The hold has gone on for `HOLD`: what the button shows is what it flips, so Stop stops and Start starts. The
    /// ring goes until the pointer moves again, and what was said of a short press is forgotten.
    fn held_long_enough(&mut self, cx: &mut Context<Self>) {
        if self.run.held.take().is_none() {
            return;
        }
        self.run.hold_timer = None;
        self.run.pointer = None;
        self.run.hint = None;
        self.run.hint_timer = None;
        self.run.letting_go = None;
        self.to_core.send(match self.sharing.running {
            Running::On { .. } => Msg::StopSharing,
            Running::Off => Msg::StartSharing,
        });
        cx.notify();
    }

    /// The press ended before `HOLD` was up, which does nothing but say to keep holding for `HINT_FOR`. A press with
    /// nothing held is no early end.
    fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(held) = self.run.held.take() else {
            return;
        };
        self.run.hold_timer = None;
        self.run.short_holds += 1;
        let number = self.run.short_holds;
        self.run.hint = Some(number);
        match held.from {
            HeldFrom::Pointer => {
                self.run.letting_go = Some(LettingGo {
                    filled: held_share(
                        cx.background_executor()
                            .now()
                            .saturating_duration_since(held.since),
                    ),
                    number,
                });
            }
            // The draft hides a ring that stood on the button at once.
            HeldFrom::Keyboard => {
                self.run.letting_go = None;
                self.run.pointer = None;
            }
        }
        self.run.hint_timer = Some(cx.spawn(async move |root, cx| {
            cx.background_executor().timer(HINT_FOR).await;
            root.update(cx, |root, cx| {
                root.run.hint = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// The pointer moved over the run button, or left it. Leaving ends a hold, as the draft's `pointerleave` does.
    fn pointer(&mut self, at: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if self.run.pointer != at {
            self.run.pointer = at;
            cx.notify();
        }
        if at.is_none() {
            self.let_go(cx);
        }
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
    pub(crate) fn shelf_is_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.desk.read(cx).shelf_is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn notice_is_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.notice.read(cx).notice_is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn card_names(&self, cx: &gpui::App) -> Vec<String> {
        self.desk.read(cx).card_names()
    }
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Until the tray exists, a window with no way back is the end of the app; once it does, Close hides to the tray.
        let to_core = self.to_core.clone();
        let toolbar = ToolbarState {
            page: self.page,
            sharing: self.sharing.clone(),
            run: self.run.look(),
            run_focus: Some(self.run_focus.clone()),
        };
        let actions = WindowActions {
            on_close: Box::new(move |_, _, _| to_core.send(Msg::Quit)),
            on_select_page: Box::new(cx.listener(|root, page: &Page, _, cx| root.open(*page, cx))),
            on_toggle_debug: Box::new(cx.listener(|root, _: &ClickEvent, window, cx| {
                root.toggle_debug(window, cx);
            })),
            run: RunActions {
                on_press: Box::new(
                    cx.listener(|root, from: &HeldFrom, _, cx| root.press(*from, cx)),
                ),
                on_let_go: Box::new(cx.listener(|root, (): &(), _, cx| root.let_go(cx))),
                on_pointer: Box::new(
                    cx.listener(|root, at: &Option<Point<Pixels>>, _, cx| root.pointer(*at, cx)),
                ),
            },
        };
        let desk = self.desk.read(cx);
        let view = WindowView::new(actions, toolbar, self.panel())
            .notice(self.notice.clone())
            .toast(desk.toast())
            .shelf_waiting(desk.shelf_waiting())
            .debug_open(self.debug.is_pressed());
        if self.pairing.read(cx).is_open() {
            return view.dialog(self.pairing.clone());
        }
        match self.desk.update(cx, |desk, cx| desk.ask_dialog(cx)) {
            Some(ask) => view.dialog(ask),
            None => view,
        }
    }
}

/// Closes the debug or the pointer window, unless it has closed itself in the meantime.
fn close_window<V: 'static>(window: WindowHandle<V>, cx: &mut App) {
    window
        .update(cx, |_, window, _| window.remove_window())
        .ok();
}
