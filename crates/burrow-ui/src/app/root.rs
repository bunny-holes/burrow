//! The root view of the desk window: the cut-corner plate, the title bar over it, and the desk under the bar.

use burrow_app::{Msg, Outbox};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};

use crate::app::window::TitleBarView;
use crate::pages::desk::DeskScreen;
use crate::shared::draw::{Corner, Cut, mark, plate};
use crate::shared::theme::Theme;

/// How much the window's top right and bottom left corners are cut.
const WINDOW_CUT: f32 = 30.;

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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        // Until the tray exists, a window with no way back is the end of the app; once it does, Close hides to the tray.
        let to_core = self.to_core.clone();
        let close = TitleBarView::new(Box::new(move |_, _, _| to_core.send(Msg::Quit)));
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(plate(
                Cut::top_right_and_bottom_left(WINDOW_CUT),
                Some(theme.panel),
                Some(theme.ink),
            ))
            .child(mark(Corner::TopLeft, theme.hair))
            .child(mark(Corner::BottomRight, theme.hair))
            .child(close)
            .child(div().flex_1().min_h(px(0.)).child(self.desk.clone()))
    }
}
