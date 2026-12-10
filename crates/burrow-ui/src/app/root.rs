//! The root view of the desk window: the window's frame, with the open page in its panel.

use burrow_app::{Msg, Outbox};
use gpui::{AnyElement, Context, Entity, IntoElement, Render, Window, div};

use crate::app::window::{Page, Running, ToolbarFacts, ToolbarState, WindowActions, WindowView};
use crate::pages::desk::DeskScreen;

/// The window's root. The page it shows is the `app` layer's own state (`design/UI.md`, "Where state lives"): no page
/// owns it and the core does not know it.
pub(crate) struct Root {
    desk: Entity<DeskScreen>,
    page: Page,
    to_core: Outbox,
}

impl Root {
    pub(crate) fn new(desk: Entity<DeskScreen>, to_core: Outbox) -> Self {
        Self {
            desk,
            page: Page::Desk,
            to_core,
        }
    }

    /// Opens the page: from a tab, or from a key that works with the focus anywhere.
    pub(crate) fn open(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    /// The open page's panel. Settings and Log have none yet.
    fn panel(&self) -> AnyElement {
        match self.page {
            Page::Desk => self.desk.clone().into_any_element(),
            Page::Settings | Page::Log => div().into_any_element(),
        }
    }

    #[cfg(test)]
    pub(crate) fn shelf_is_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.desk.read(cx).shelf_is_focused(window)
    }

    #[cfg(test)]
    pub(crate) fn notice_is_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.desk.read(cx).notice_is_focused(window)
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
    }
}
