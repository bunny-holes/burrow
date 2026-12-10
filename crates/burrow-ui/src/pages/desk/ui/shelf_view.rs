use std::rc::Rc;

use burrow_domain::ComputerId;
use gpui::{
    App, FocusHandle, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, relative,
};

use super::card_face::{MARGIN_BOTTOM, MARGIN_SIDE, MARGIN_TOP};
use super::shelf_card_view::{ShelfCardLook, ShelfCardState, ShelfCardView};
use crate::shared::callback::Callback;
use crate::shared::draw::{Cut, focus_ring, focus_visible};
use crate::shared::theme::Theme;

/// The shelf has the board's five columns; empty cells keep them, and more computers scroll sideways.
const MIN_CELLS: usize = 5;
/// A cell is a fifth of the shelf's width, four to three, with a 12px line under it.
const CELL_ASPECT: f32 = 4. / 3.;
const CELL_FOOT: f32 = 12.;

#[derive(Clone, PartialEq, Default, Debug)]
pub(crate) struct ShelfState {
    pub(crate) cards: Vec<ShelfCardState>,
}

impl ShelfState {
    /// How many computers wait to be placed or ignored: the new ones.
    pub(crate) fn waiting(&self) -> usize {
        self.cards
            .iter()
            .filter(|card| card.look == ShelfCardLook::New)
            .count()
    }

    #[cfg(test)]
    pub(in crate::pages::desk) fn card_names(&self) -> Vec<String> {
        self.cards
            .iter()
            .map(|card| card.name.to_string())
            .collect()
    }
}

/// What the shelf's buttons do, given the computer they are under.
pub(crate) struct ShelfActions {
    /// The ignore button was pressed.
    pub(crate) on_ignore: Callback<ComputerId>,
    /// The restore button was pressed.
    pub(crate) on_restore: Callback<ComputerId>,
}

/// The computers heard nearby, one in each cell.
#[derive(IntoElement)]
pub(crate) struct ShelfView {
    state: ShelfState,
    actions: ShelfActions,
    focus: Option<FocusHandle>,
}

impl ShelfView {
    pub(crate) fn new(state: ShelfState, actions: ShelfActions) -> Self {
        Self {
            state,
            actions,
            focus: None,
        }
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
        // Counted to say it to a screen reader, as the draft's hidden "N waiting" does.
        let waiting = self.state.waiting();
        let actions = Rc::new(self.actions);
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
            .child(scrolling_shelf(
                self.focus.as_ref(),
                theme,
                (cells, waiting),
                cards,
                &actions,
            ))
    }
}

fn scrolling_shelf(
    handle: Option<&FocusHandle>,
    theme: Theme,
    (cells, waiting): (usize, usize),
    mut cards: impl Iterator<Item = ShelfCardState>,
    actions: &Rc<ShelfActions>,
) -> impl IntoElement {
    div()
        .id("shelf")
        .debug_selector(|| "shelf".into())
        .role(Role::Region)
        .aria_label("Found nearby")
        .aria_description(format!("{waiting} waiting"))
        .when_some(handle, InteractiveElement::track_focus)
        .flex()
        .w_full()
        .overflow_x_scroll()
        .border_1()
        .border_dashed()
        .border_color(theme.hair)
        .children((0..cells).map(|index| {
            div()
                .w(relative(1. / MIN_CELLS as f32))
                .flex_none()
                .flex()
                .flex_col()
                .when(index > 0, |cell| {
                    cell.border_l_1().border_dashed().border_color(theme.hair)
                })
                .child(cell_box(cards.next(), actions))
                .child(div().h(px(CELL_FOOT)))
        }))
}

/// The four-to-three box of a cell, with its card standing in it where the board's card stands in its cell.
fn cell_box(card: Option<ShelfCardState>, actions: &Rc<ShelfActions>) -> impl IntoElement {
    div()
        .w_full()
        .aspect_ratio(CELL_ASPECT)
        .flex()
        .flex_col()
        .children(card.map(|card| {
            div()
                .flex_1()
                .mx(relative(MARGIN_SIDE))
                .mt(relative(MARGIN_TOP))
                .mb(relative(MARGIN_BOTTOM))
                .child(ShelfCardView::new(card, Rc::clone(actions)))
        }))
}
