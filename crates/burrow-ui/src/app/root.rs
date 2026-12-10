//! The root view of the desk window: the window's frame, with the open page in its panel.

use burrow_app::{Msg, Outbox, Snapshot};
use gpui::{AnyElement, Context, Entity, IntoElement, Render, Subscription, Window};

use crate::app::window::{Page, Running, ToolbarFacts, ToolbarState, WindowActions, WindowView};
use crate::pages::desk::{DeskScreen, NoticeScreen, ShowShelf};
use crate::pages::log::{LogState, LogView};
use crate::pages::settings::{SettingsState, SettingsView};

/// The window's root. The page it shows is the `app` layer's own state (`design/UI.md`, "Where state lives"): no page
/// owns it and the core does not know it.
pub(crate) struct Root {
    desk: Entity<DeskScreen>,
    /// The notice floats over the panel whichever page is open, so no page owns it.
    notice: Entity<NoticeScreen>,
    page: Page,
    to_core: Outbox,
    /// Hears the notice when it is pressed.
    _notice_press: Subscription,
}

impl Root {
    pub(crate) fn new(
        desk: Entity<DeskScreen>,
        notice: Entity<NoticeScreen>,
        to_core: Outbox,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let notice_press =
            cx.subscribe_in(&notice, window, |root, _, _: &ShowShelf, window, cx| {
                root.show_shelf(window, cx);
            });
        Self {
            desk,
            notice,
            page: Page::Desk,
            to_core,
            _notice_press: notice_press,
        }
    }

    /// Hands the latest snapshot to the pages and the notice. The Desk tab's dot follows the shelf, so the root draws
    /// again too.
    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.desk.update(cx, |desk, cx| desk.show(snapshot, cx));
        self.notice
            .update(cx, |notice, cx| notice.show(snapshot, cx));
        cx.notify();
    }

    /// Opens the page: from a tab, or from a key that works with the focus anywhere.
    pub(crate) fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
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
        // The core cannot share yet (slice 2), so the toolbar is in the draft's stopped state, with no values.
        let toolbar = ToolbarState {
            page: self.page,
            running: Running::Off,
            facts: ToolbarFacts::default(),
        };
        let actions = WindowActions {
            on_close: Box::new(move |_, _, _| to_core.send(Msg::Quit)),
            on_select_page: Box::new(cx.listener(|root, page: &Page, _, cx| root.open(*page, cx))),
        };
        WindowView::new(actions, toolbar, self.panel())
            .notice(self.notice.clone())
            .shelf_waiting(self.desk.read(cx).shelf_waiting())
    }
}
