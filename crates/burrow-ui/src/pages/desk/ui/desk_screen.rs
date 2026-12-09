use burrow_app::Snapshot;
use gpui::{Context, IntoElement, Render, Window, div, prelude::*, px};

use super::shelf_view::{ShelfState, ShelfView};
use crate::pages::desk::api;
use crate::shared::theme::Theme;

/// The desk window's content. It draws the last snapshot's shelf and holds no rule.
pub(crate) struct DeskScreen {
    shelf: ShelfState,
}

impl DeskScreen {
    pub(crate) fn new() -> Self {
        Self {
            shelf: ShelfState::default(),
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.shelf = api::shelf_state(snapshot);
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn card_names(&self) -> Vec<String> {
        self.shelf.card_names()
    }
}

impl Render for DeskScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .size_full()
            .bg(theme.ground)
            .p(px(24.))
            .child(ShelfView::new(self.shelf.clone()))
    }
}
