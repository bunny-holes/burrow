use gpui::{
    App, FocusHandle, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::shelf_card_view::{ShelfCardState, ShelfCardView};
use crate::shared::theme::Theme;

/// The shelf has the board's five columns; empty cells keep them, and more computers scroll sideways.
const MIN_CELLS: usize = 5;
const CELL_WIDTH: f32 = 200.;
const CELL_PADDING: f32 = 18.;

#[derive(Clone, PartialEq, Default, Debug)]
pub(crate) struct ShelfState {
    pub(crate) cards: Vec<ShelfCardState>,
}

impl ShelfState {
    #[cfg(test)]
    pub(in crate::pages::desk) fn card_names(&self) -> Vec<String> {
        self.cards
            .iter()
            .map(|card| card.name.to_string())
            .collect()
    }
}

/// The computers heard nearby, one in each cell.
#[derive(IntoElement)]
pub(crate) struct ShelfView {
    state: ShelfState,
    focus: Option<FocusHandle>,
}

impl ShelfView {
    pub(crate) fn new(state: ShelfState) -> Self {
        Self { state, focus: None }
    }

    /// Lets the keyboard focus rest on the shelf, through `handle`.
    pub(crate) fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

impl RenderOnce for ShelfView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let cells = self.state.cards.len().max(MIN_CELLS);
        let mut cards = self.state.cards.into_iter();
        div()
            .id("shelf")
            .debug_selector(|| "shelf".into())
            .aria_label("Found nearby")
            .when_some(self.focus.as_ref(), |shelf, handle| {
                shelf.track_focus(handle)
            })
            .flex()
            .w_full()
            .overflow_x_scroll()
            .border_1()
            .border_dashed()
            .border_color(theme.hair)
            .children((0..cells).map(|index| {
                div()
                    .w(px(CELL_WIDTH))
                    .flex_none()
                    .py(px(CELL_PADDING))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(index > 0, |cell| {
                        cell.border_l_1().border_dashed().border_color(theme.hair)
                    })
                    .children(cards.next().map(ShelfCardView::new))
            }))
    }
}
