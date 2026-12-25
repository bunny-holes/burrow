use std::rc::Rc;

use burrow_domain::{Cell, ComputerId, Edge, Os, PairingCode};
use saseon::board::{Piece, PieceVariant};
use saseon::component::Size;
use saseon::theme::{Theme, Tone};
use saseon::{
    Icon, IconName, Placement, Selectable as _, SharedString, Sizable as _, ThemeStyled as _,
};

use super::board_view::{BoardInput, OnBoardInput};
use crate::entities::computer::os_icon;

/// What the card says, as in the draft: orange is this computer, white is connected, dashed is waiting for its code,
/// hatched is offline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CardLook {
    ThisComputer,
    Connected,
    /// Placed here, and its user has not typed this code there yet.
    Waiting(PairingCode),
    Offline,
}

impl CardLook {
    fn variant(self) -> PieceVariant {
        match self {
            CardLook::ThisComputer => PieceVariant::Accent,
            CardLook::Connected => PieceVariant::Default,
            CardLook::Waiting(_) => PieceVariant::Pending,
            CardLook::Offline => PieceVariant::Offline,
        }
    }

    /// What a screen reader hears of the card.
    fn said(self) -> &'static str {
        match self {
            CardLook::ThisComputer => "this computer",
            CardLook::Connected => "connected",
            CardLook::Waiting(_) => "waiting for its code",
            CardLook::Offline => "offline",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct BoardCardState {
    pub(crate) id: ComputerId,
    pub(crate) name: SharedString,
    pub(crate) os: Os,
    pub(crate) cell: Cell,
    pub(crate) look: CardLook,
    /// Its own mouse and keyboard are the ones in use.
    pub(crate) in_control: bool,
    pub(crate) selected: bool,
    /// The computer that arranges the two, when that is the other one: the card stays where it puts it.
    pub(crate) arranged_on: Option<SharedString>,
    /// Whether the user may pick it up: not this computer, which stays in the middle, and not one arranged on the other.
    pub(crate) movable: bool,
    /// How this desk and the computer's disagree on where the two stand, in a sentence; none while they agree.
    pub(crate) disagrees: Option<SharedString>,
}

impl BoardCardState {
    /// What a screen reader hears: whose card it is, its cell, and what its look and its marks say.
    fn said(&self) -> SharedString {
        let code = match self.look {
            CardLook::Waiting(code) => format!(", code {code}"),
            CardLook::ThisComputer | CardLook::Connected | CardLook::Offline => String::new(),
        };
        let arranged = self
            .arranged_on
            .as_ref()
            .map_or_else(String::new, |on| format!(", arranged on {on}"));
        let in_control = if self.in_control { ", in control" } else { "" };
        let disagrees = if self.disagrees.is_some() {
            ", desks disagree"
        } else {
            ""
        };
        format!(
            "{}, column {}, row {}, {}{code}{arranged}{in_control}{disagrees}",
            self.name,
            char::from(b'A' + self.cell.column()),
            self.cell.row() + 1,
            self.look.said(),
        )
        .into()
    }
}

/// A computer on the board: a screen on its stand, which the user picks up where it may be moved. Without `on_input` it
/// only shows.
pub(super) fn board_card(
    state: BoardCardState,
    lifted: bool,
    on_input: Option<&OnBoardInput>,
    theme: &Theme,
) -> Piece {
    let said = state.said();
    let BoardCardState {
        id,
        name,
        os,
        look,
        in_control,
        selected,
        movable,
        disagrees,
        cell: _,
        arranged_on: _,
    } = state;
    let mut card = Piece::new(format!("board-card-{}", id.as_str()), name)
        .accessibility_label(said)
        .with_variant(look.variant())
        .icon(os_icon(os))
        .stand(true)
        .selected(selected)
        .lifted(lifted);
    if in_control {
        let tone = if look == CardLook::ThisComputer {
            Tone::OnAccent
        } else {
            Tone::Ink
        };
        card = card.mark(
            Icon::new(IconName::Cursor)
                .with_size(Size::Small)
                .tone(tone, theme),
        );
    }
    if let Some(said) = disagrees {
        // Its tip and its name say how the desks disagree.
        card = card.mark(
            Icon::new(IconName::Warn)
                .id(format!("board-card-disagrees-{}", id.as_str()))
                .with_size(Size::Small)
                .accessibility_label(said),
        );
    }
    if let CardLook::Waiting(code) = look {
        card = card.meta(code.to_string());
    }
    let Some(on_input) = on_input else {
        return card;
    };
    let (choosing, chosen) = (Rc::clone(on_input), id.clone());
    let (nudging, nudged) = (Rc::clone(on_input), id.clone());
    let card = card
        .on_click(move |_, window, cx| {
            choosing(&BoardInput::Chosen(chosen.clone()), window, cx);
        })
        .on_nudge(move |toward: &Placement, window, cx| {
            let edge = match toward {
                Placement::Left => Edge::Left,
                Placement::Right => Edge::Right,
                Placement::Top => Edge::Top,
                Placement::Bottom => Edge::Bottom,
            };
            nudging(&BoardInput::Nudged(nudged.clone(), edge), window, cx);
        });
    if !movable {
        return card;
    }
    let lifting = Rc::clone(on_input);
    card.on_lift(move |_, window, cx| lifting(&BoardInput::Lifted(id.clone()), window, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn this_computer() -> BoardCardState {
        BoardCardState {
            id: ComputerId::from_claim("this").expect("a test id is valid"),
            name: "this-mac".into(),
            os: Os::Mac,
            cell: Cell::MIDDLE,
            look: CardLook::ThisComputer,
            in_control: false,
            selected: true,
            arranged_on: None,
            movable: false,
            disagrees: None,
        }
    }

    #[test]
    fn a_card_names_its_cell() {
        assert_eq!(
            this_computer().said(),
            "this-mac, column C, row 2, this computer"
        );
    }

    #[test]
    fn a_card_tells_who_is_in_control_and_what_its_look_says() {
        let state = BoardCardState {
            look: CardLook::Offline,
            in_control: true,
            cell: Cell::new(4, 2).expect("on the board"),
            ..this_computer()
        };

        assert_eq!(
            state.said(),
            "this-mac, column E, row 3, offline, in control"
        );
    }

    #[test]
    fn a_card_tells_its_code_while_it_waits_and_where_it_is_arranged() {
        let waiting = BoardCardState {
            name: "air-13".into(),
            look: CardLook::Waiting(PairingCode::from_random(482_913_u32.to_be_bytes())),
            cell: Cell::new(3, 1).expect("on the board"),
            ..this_computer()
        };
        let arranged = BoardCardState {
            name: "thinkpad".into(),
            look: CardLook::Connected,
            cell: Cell::new(1, 1).expect("on the board"),
            arranged_on: Some("thinkpad".into()),
            ..this_computer()
        };

        assert_eq!(
            waiting.said(),
            "air-13, column D, row 2, waiting for its code, code 482 913"
        );
        assert_eq!(
            arranged.said(),
            "thinkpad, column B, row 2, connected, arranged on thinkpad"
        );
    }

    #[test]
    fn a_card_whose_desks_disagree_says_so() {
        let state = BoardCardState {
            name: "macpro-xiyo".into(),
            look: CardLook::Connected,
            cell: Cell::new(1, 0).expect("on the board"),
            arranged_on: Some("macpro-xiyo".into()),
            disagrees: Some(
                "Desks disagree: macpro-xiyo belongs where another macpro-xiyo stands".into(),
            ),
            ..this_computer()
        };

        assert_eq!(
            state.said(),
            "macpro-xiyo, column B, row 1, connected, arranged on macpro-xiyo, desks disagree"
        );
    }
}
