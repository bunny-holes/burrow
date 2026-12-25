use std::rc::Rc;

use burrow_domain::{ComputerId, DESK_COLUMNS};
use saseon::board::Shelf;
use saseon::{ActiveTheme as _, App, FocusHandle, IntoElement, RenderOnce, Window};

use super::shelf_card_view::{ShelfCardLook, ShelfCardState, shelf_card};
use crate::shared::callback::Callback;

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
#[expect(
    clippy::struct_field_names,
    reason = "every View's callbacks are named `on_…`, as the others' are"
)]
pub(crate) struct ShelfActions {
    /// A new computer's card was pressed to drag it onto the board.
    pub(crate) on_drag: Callback<ComputerId>,
    /// The ignore button was pressed.
    pub(crate) on_ignore: Callback<ComputerId>,
    /// The restore button was pressed.
    pub(crate) on_restore: Callback<ComputerId>,
    /// The place button was pressed: it starts choosing a cell for the computer, or stops.
    pub(crate) on_place: Callback<ComputerId>,
    /// The undo button was pressed, under a computer that was placed.
    pub(crate) on_undo: Callback<ComputerId>,
}

/// The computers heard nearby, one in each cell of a shelf as wide as the board.
#[derive(IntoElement)]
pub(crate) struct ShelfView {
    state: ShelfState,
    actions: ShelfActions,
    focus: Option<FocusHandle>,
    /// The computer whose cell is being chosen.
    picking: Option<ComputerId>,
    dragging: Option<ComputerId>,
}

impl ShelfView {
    pub(crate) fn new(state: ShelfState, actions: ShelfActions) -> Self {
        Self {
            state,
            actions,
            focus: None,
            picking: None,
            dragging: None,
        }
    }

    /// Draws the card of this computer as the one being placed.
    pub(crate) fn picking(mut self, computer: Option<ComputerId>) -> Self {
        self.picking = computer;
        self
    }

    pub(super) fn dragging(mut self, computer: ComputerId) -> Self {
        self.dragging = Some(computer);
        self
    }

    /// Lets the keyboard focus rest on the shelf, through `handle`.
    pub(crate) fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

impl RenderOnce for ShelfView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let waiting = self.state.waiting();
        let actions = Rc::new(self.actions);
        let (picking, dragging) = (self.picking, self.dragging);
        let row = Shelf::new("shelf", DESK_COLUMNS.into())
            .accessibility_label("Found nearby")
            .accessibility_description(format!("{waiting} waiting"))
            .pieces(self.state.cards.into_iter().map(|card| {
                let picked = picking.as_ref() == Some(&card.id);
                let dragged = dragging.as_ref() == Some(&card.id);
                shelf_card(card, &actions, picked, dragged, &theme)
            }));
        match &self.focus {
            Some(focus) => row.track_focus(focus),
            None => row,
        }
    }
}
