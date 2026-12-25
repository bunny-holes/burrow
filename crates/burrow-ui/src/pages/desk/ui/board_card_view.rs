use std::rc::Rc;

use burrow_domain::{Cell, ComputerId, Edge, Os, PairingCode};
use saseon::Icon;
use saseon::IconName;
use saseon::draw::{Border, Cut, edged_plate, focus_ring, focus_visible, hatch};
use saseon::theme::{MONO, Theme};
use saseon::{
    App, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div,
    prelude::FluentBuilder, px, relative,
};

use super::board_view::{BoardInput, OnBoardInput};
use super::card_face::{PLATE_CUT, brackets, glyph, icon_row, name_label, name_text};
use crate::shared::theme::accent_on_panel2;

/// What the plate says, as in the draft: orange is this computer, white is connected, dashed is waiting for its code,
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
    /// What a screen reader hears of the plate.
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

/// The stand under the screen: a 9px stem and a 30px foot.
pub(super) const STEM: f32 = 9.;
const FOOT: f32 = 30.;

/// A computer on the board. Its stand hangs below the plate until the user picks it up.
#[derive(IntoElement)]
pub(super) struct BoardCardView {
    state: BoardCardState,
    dragging: bool,
    on_input: Option<OnBoardInput>,
}

impl BoardCardView {
    pub(super) fn new(
        state: BoardCardState,
        dragging: bool,
        on_input: Option<OnBoardInput>,
    ) -> Self {
        Self {
            state,
            dragging,
            on_input,
        }
    }
}

impl RenderOnce for BoardCardView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let id = self.state.id.clone();
        let movable = self.state.movable;
        let face = card(self.state, &theme)
            .when(self.dragging, |face| face.cursor_grabbing().opacity(0.8))
            .when(!self.dragging, |face| {
                face.when(movable, Styled::cursor_grab).child(stand(&theme))
            });
        let Some(on_input) = self.on_input else {
            return face;
        };
        let focus = window
            .use_keyed_state(
                SharedString::from(format!("board-card-focus-{}", id.as_str())),
                cx,
                |_, cx| cx.focus_handle().tab_stop(true),
            )
            .read(cx)
            .clone();
        let pressing = Rc::clone(&on_input);
        let pressed_id = id.clone();
        face.track_focus(&focus)
            .when(focus_visible(&focus, window), |face| {
                face.child(focus_ring(Cut::top_right(PLATE_CUT), theme.ring()))
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                pressing(&BoardInput::Pressed(pressed_id.clone()), window, cx);
            })
            .on_key_down(move |event, window, cx| {
                let toward = match event.keystroke.key.as_str() {
                    "left" => Edge::Left,
                    "right" => Edge::Right,
                    "up" => Edge::Top,
                    "down" => Edge::Bottom,
                    _ => return,
                };
                window.prevent_default();
                cx.stop_propagation();
                on_input(&BoardInput::Nudged(id.clone(), toward), window, cx);
            })
    }
}

/// The card: its plate, icons and name, the stand under it and, when chosen, the brackets around it.
fn card(state: BoardCardState, theme: &Theme) -> Stateful<Div> {
    let BoardCardState {
        id,
        name,
        os,
        cell,
        look,
        in_control,
        selected,
        arranged_on,
        movable: _,
        disagrees,
    } = state;
    let (foreground, plate_fill, border) = match look {
        CardLook::ThisComputer => (
            theme.onaccent(),
            Some(theme.accent()),
            Border::Solid(theme.ink()),
        ),
        CardLook::Connected => (theme.ink(), Some(theme.panel()), Border::Solid(theme.ink())),
        CardLook::Waiting(_) => (
            theme.ink(),
            Some(theme.panel()),
            Border::Dashed(theme.ink()),
        ),
        CardLook::Offline => (theme.muted(), None, Border::Solid(theme.ink())),
    };
    let key = SharedString::from(format!("board-card-{}", id.as_str()));
    let code = match look {
        CardLook::Waiting(code) => format!(", code {code}"),
        CardLook::ThisComputer | CardLook::Connected | CardLook::Offline => String::new(),
    };
    let arranged = arranged_on
        .as_ref()
        .map_or_else(String::new, |on| format!(", arranged on {on}"));
    let label = SharedString::from(format!(
        "{name}, column {}, row {}, {}{code}{arranged}{}{}",
        char::from(b'A' + cell.column()),
        cell.row() + 1,
        look.said(),
        if in_control { ", in control" } else { "" },
        if disagrees.is_some() {
            ", desks disagree"
        } else {
            ""
        },
    ));
    let mark_key = SharedString::from(format!("board-card-disagrees-{}", id.as_str()));
    div()
        .id(key.clone())
        .debug_selector(|| key.to_string())
        .role(Role::Button)
        .aria_label(label)
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .relative()
        .size_full()
        .flex()
        .flex_col()
        // The plate's 1px border.
        .p(px(1.))
        .text_color(foreground)
        // An offline computer is hatched, like a plate with nothing behind it; the border goes over the hatch.
        .when(look == CardLook::Offline, |card| {
            card.child(hatch(
                Cut::top_right(PLATE_CUT),
                theme.hair(),
                theme.panel(),
            ))
        })
        .child(edged_plate(
            Cut::top_right(PLATE_CUT),
            plate_fill,
            Some(border),
        ))
        .child(
            icon_row(os, foreground)
                .opacity(0.8)
                .when(in_control, |row| {
                    row.child(glyph(IconName::Cursor, foreground))
                })
                // saseon's mark of a state: a warning glyph whose tip and name say how the desks disagree.
                .when_some(disagrees, |row, said| {
                    row.child(
                        Icon::new(IconName::Warn)
                            .id(mark_key)
                            .accessibility_label(said),
                    )
                }),
        )
        .map(|card| match look {
            CardLook::Waiting(code) => card.child(waiting_label(name, code, theme)),
            CardLook::ThisComputer | CardLook::Connected | CardLook::Offline => {
                card.child(name_label(name))
            }
        })
        .when(selected, |card| {
            card.child(brackets(accent_on_panel2(theme)))
        })
}

/// The draft's 12px code line, 2px under the name; the two stand together in the middle of the card.
const CODE_SIZE: f32 = 12.;
const CODE_GAP: f32 = 2.;

/// The name of a computer that waits, and under it the code its user types there.
fn waiting_label(name: SharedString, code: PairingCode, theme: &Theme) -> impl IntoElement {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px(px(4.))
        .pb(px(8.))
        .child(name_text(name))
        .child(
            div()
                .debug_selector(|| "board-card-code".to_owned())
                .mt(px(CODE_GAP))
                .font_family(MONO)
                .text_size(px(CODE_SIZE))
                .line_height(px(CODE_SIZE * 1.5))
                .text_color(theme.muted())
                .child(code.to_string()),
        )
}

/// The stand under the screen: a stem down from the middle, and a foot across its end.
fn stand(theme: &Theme) -> impl IntoElement {
    div()
        .child(
            div()
                .absolute()
                .top_full()
                .left(relative(0.5))
                .w(px(1.))
                .h(px(STEM))
                .bg(theme.ink()),
        )
        .child(
            div()
                .absolute()
                .top_full()
                .mt(px(STEM))
                .left(relative(0.5))
                .ml(px(-FOOT / 2.))
                .w(px(FOOT))
                .h(px(1.))
                .bg(theme.ink()),
        )
}

#[cfg(test)]
mod tests {
    use saseon::Element;

    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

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
    fn the_board_card_is_enabled_and_names_its_cell() {
        let mut node = accesskit::Node::new(Role::Button);

        card(
            this_computer(),
            &Theme::new(&Scheme::SASEON, ThemeMode::Light),
        )
        .into_element()
        .write_a11y_info(&mut node);

        assert!(!node.is_disabled());
        assert_eq!(
            node.label(),
            Some("this-mac, column C, row 2, this computer")
        );
        assert_eq!(node.toggled(), Some(Toggled::True));
    }

    #[test]
    fn the_card_tells_who_is_in_control_and_what_the_plate_says() {
        let state = BoardCardState {
            look: CardLook::Offline,
            in_control: true,
            selected: false,
            cell: Cell::new(4, 2).expect("on the board"),
            ..this_computer()
        };
        let mut node = accesskit::Node::new(Role::Button);

        card(state, &Theme::new(&Scheme::SASEON, ThemeMode::Light))
            .into_element()
            .write_a11y_info(&mut node);

        assert_eq!(
            node.label(),
            Some("this-mac, column E, row 3, offline, in control")
        );
        assert_eq!(node.toggled(), Some(Toggled::False));
    }

    #[test]
    fn a_card_tells_its_code_while_it_waits_and_where_it_is_arranged() {
        let waiting = BoardCardState {
            name: "air-13".into(),
            look: CardLook::Waiting(PairingCode::from_random(482_913_u32.to_be_bytes())),
            cell: Cell::new(3, 1).expect("on the board"),
            selected: false,
            movable: true,
            ..this_computer()
        };
        let arranged = BoardCardState {
            name: "thinkpad".into(),
            look: CardLook::Connected,
            cell: Cell::new(1, 1).expect("on the board"),
            selected: false,
            arranged_on: Some("thinkpad".into()),
            ..this_computer()
        };
        let label = |state| {
            let mut node = accesskit::Node::new(Role::Button);
            card(state, &Theme::new(&Scheme::SASEON, ThemeMode::Light))
                .into_element()
                .write_a11y_info(&mut node);
            node.label().map(str::to_owned)
        };

        assert_eq!(
            label(waiting).as_deref(),
            Some("air-13, column D, row 2, waiting for its code, code 482 913")
        );
        assert_eq!(
            label(arranged).as_deref(),
            Some("thinkpad, column B, row 2, connected, arranged on thinkpad")
        );
    }

    #[test]
    fn a_card_whose_desks_disagree_says_so() {
        let state = BoardCardState {
            name: "macpro-xiyo".into(),
            look: CardLook::Connected,
            cell: Cell::new(1, 0).expect("on the board"),
            selected: false,
            arranged_on: Some("macpro-xiyo".into()),
            disagrees: Some(
                "Desks disagree: macpro-xiyo belongs where another macpro-xiyo stands".into(),
            ),
            ..this_computer()
        };
        let mut node = accesskit::Node::new(Role::Button);

        card(state, &Theme::new(&Scheme::SASEON, ThemeMode::Light))
            .into_element()
            .write_a11y_info(&mut node);

        assert_eq!(
            node.label(),
            Some(
                "macpro-xiyo, column B, row 1, connected, arranged on macpro-xiyo, desks disagree"
            )
        );
    }
}
