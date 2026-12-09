use gpui::{
    App, FocusHandle, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::shelf_card_view::{ShelfCardState, ShelfCardView};
use crate::shared::draw::{Cut, focus_ring, focus_visible};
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let cells = self.state.cards.len().max(MIN_CELLS);
        let cards = self.state.cards.into_iter();
        let ring = self
            .focus
            .as_ref()
            .is_some_and(|handle| focus_visible(handle, window));
        // The shelf scrolls, so what it holds is clipped to it: the ring stands outside, around the scrolling box.
        div()
            .relative()
            .w_full()
            .when(ring, |frame| {
                frame.child(focus_ring(Cut::default(), theme.accent))
            })
            .child(scrolling_shelf(self.focus.as_ref(), theme, cells, cards))
    }
}

fn scrolling_shelf(
    handle: Option<&FocusHandle>,
    theme: Theme,
    cells: usize,
    mut cards: impl Iterator<Item = ShelfCardState>,
) -> impl IntoElement {
    div()
        .id("shelf")
        .debug_selector(|| "shelf".into())
        .aria_label("Found nearby")
        .when_some(handle, InteractiveElement::track_focus)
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
