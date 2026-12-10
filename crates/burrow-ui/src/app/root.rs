//! The root view of the desk window: the window's frame, with the desk in its panel.

use burrow_app::{Msg, Outbox};
use gpui::{Context, Entity, IntoElement, Render, Window};

use crate::app::window::{PageTitle, Running, ToolbarFacts, ToolbarState, WindowView};
use crate::pages::desk::DeskScreen;
use crate::shared::assets::Icon;

pub(crate) struct Root {
    desk: Entity<DeskScreen>,
    to_core: Outbox,
}

impl Root {
    pub(crate) fn new(desk: Entity<DeskScreen>, to_core: Outbox) -> Self {
        Self { desk, to_core }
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
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // Until the tray exists, a window with no way back is the end of the app; once it does, Close hides to the tray.
        let to_core = self.to_core.clone();
        // The core cannot share yet (slice 2), so the toolbar is in the draft's stopped state, with no values.
        let toolbar = ToolbarState {
            page: PageTitle {
                icon: Icon::Layout,
                name: "Desk".into(),
            },
            running: Running::Off,
            facts: ToolbarFacts::default(),
        };
        WindowView::new(
            Box::new(move |_, _, _| to_core.send(Msg::Quit)),
            toolbar,
            self.desk.clone(),
        )
    }
}
