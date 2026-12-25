use std::rc::Rc;

use burrow_domain::{ComputerId, Os};
use saseon::board::{Piece, PieceVariant};
use saseon::button::{Button, ButtonVariants as _};
use saseon::component::Size;
use saseon::draw::{NewRing, empty_ring, live_ring};
use saseon::theme::Theme;
use saseon::{IconName, Placement, Selectable as _, SharedString, Sizable as _};

use super::shelf_view::ShelfActions;
use crate::entities::computer::os_icon;
use crate::pages::desk::lib::os_name;
use crate::shared::callback::Callback;

/// What the card says of the computer, as the draft's shelf does: new, ignored, or placed on the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShelfCardLook {
    /// Heard nearby and waiting to be placed or ignored.
    New,
    /// Ignored: set aside in its place, and it can be taken back.
    Ignored,
    /// Placed on the board: it can be taken back.
    Placed,
}

impl ShelfCardLook {
    /// What a screen reader hears of the card.
    fn said(self) -> &'static str {
        match self {
            ShelfCardLook::New => "waiting",
            ShelfCardLook::Ignored => "ignored",
            ShelfCardLook::Placed => "placed",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ShelfCardState {
    pub(crate) id: ComputerId,
    pub(crate) name: SharedString,
    pub(crate) os: Os,
    pub(crate) look: ShelfCardLook,
}

/// The ring at a card's top right.
const RING: f32 = 14.;

/// A computer heard nearby, as a card on the shelf, with what can be done about it under it. The user drags a new one onto
/// the board, or presses Place and chooses a cell; meanwhile (`picked`) its Place button says Cancel.
pub(super) fn shelf_card(
    state: ShelfCardState,
    actions: &Rc<ShelfActions>,
    picked: bool,
    dragged: bool,
    theme: &Theme,
) -> Piece {
    let ShelfCardState { id, name, os, look } = state;
    let card = Piece::new(format!("shelf-card-{}", id.as_str()), name.clone())
        .accessibility_label(format!("{name}, {}, {}", os_name(os), look.said()))
        .icon(os_icon(os))
        .selected(picked)
        .lifted(dragged);
    let command = |kind, says: &str, does: &'static str, icon, action| {
        command(&id, kind, says.to_owned(), does, icon, actions, action)
    };
    match look {
        ShelfCardLook::New => {
            let place = if picked {
                command("place", "Cancel", "Cancel", IconName::ArrowUp, |a| {
                    &a.on_place
                })
            } else {
                command(
                    "place",
                    &format!("Place {name}"),
                    "Place",
                    IconName::ArrowUp,
                    |a| &a.on_place,
                )
            };
            let ignore = command(
                "ignore",
                &format!("Ignore {name}"),
                "Ignore",
                IconName::Close,
                |a| &a.on_ignore,
            );
            let (actions, lifted) = (Rc::clone(actions), id.clone());
            card.with_variant(PieceVariant::New)
                .mark(NewRing::new(RING, theme.accent()))
                .action(ignore.ghost())
                .action(place.selected(picked).toggled(picked))
                .on_lift(move |_, window, cx| (actions.on_drag)(&lifted, window, cx))
        }
        ShelfCardLook::Ignored => {
            let restore = command(
                "restore",
                &format!("Restore {name}"),
                "Restore",
                IconName::Undo,
                |a| &a.on_restore,
            );
            card.with_variant(PieceVariant::Aside)
                .mark(empty_ring(RING, theme.muted()))
                .action(restore.ghost())
        }
        ShelfCardLook::Placed => {
            let undo = command(
                "undo",
                &format!("Undo placing {name}"),
                "Undo",
                IconName::Undo,
                |a| &a.on_undo,
            );
            card.with_variant(PieceVariant::Aside)
                .mark(live_ring(RING, theme.muted()))
                .action(undo.ghost())
        }
    }
}

/// A small button under a card. A screen reader hears `says`, which names the computer; the tip over it is `does`.
fn command(
    id: &ComputerId,
    kind: &'static str,
    says: String,
    does: &'static str,
    icon: IconName,
    actions: &Rc<ShelfActions>,
    action: fn(&ShelfActions) -> &Callback<ComputerId>,
) -> Button {
    let (actions, computer) = (Rc::clone(actions), id.clone());
    Button::icon_only(format!("shelf-{kind}-{}", id.as_str()), icon, says)
        .tooltip(does)
        .tooltip_placement(Placement::Top)
        .with_size(Size::Small)
        .on_click(move |_, window, cx| action(&actions)(&computer, window, cx))
}
