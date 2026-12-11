use std::rc::Rc;

use burrow_domain::{Cell, ComputerId, Edge, Os};
use gpui::{
    App, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div,
    prelude::FluentBuilder, px, relative,
};
use saseon::assets::Icon;
use saseon::draw::{Cut, focus_ring, focus_visible, hatch, plate};
use saseon::theme::Theme;

use super::board_view::{BoardInput, OnBoardInput};
use super::card_face::{PLATE_CUT, brackets, glyph, icon_row, name_label};
use crate::shared::theme::accent_on_panel2;

/// What the plate says, as in the draft: orange is this computer, white is connected, hatched is offline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CardLook {
    ThisComputer,
    Connected,
    Offline,
}

impl CardLook {
    /// What a screen reader hears of the plate.
    fn said(self) -> &'static str {
        match self {
            CardLook::ThisComputer => "this computer",
            CardLook::Connected => "connected",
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
        let face = card(self.state, theme)
            .when(self.dragging, |face| face.cursor_grabbing().opacity(0.8))
            .when(!self.dragging, |face| {
                face.cursor_grab().child(stand(theme))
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
                face.child(focus_ring(
                    Cut::top_right(PLATE_CUT),
                    accent_on_panel2(&theme),
                ))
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
fn card(state: BoardCardState, theme: Theme) -> Stateful<Div> {
    let BoardCardState {
        id,
        name,
        os,
        cell,
        look,
        in_control,
        selected,
    } = state;
    let (foreground, plate_fill) = match look {
        CardLook::ThisComputer => (theme.onaccent, Some(theme.accent)),
        CardLook::Connected => (theme.ink, Some(theme.panel)),
        CardLook::Offline => (theme.muted, None),
    };
    let key = SharedString::from(format!("board-card-{}", id.as_str()));
    let label = SharedString::from(format!(
        "{name}, column {}, row {}, {}{}",
        char::from(b'A' + cell.column()),
        cell.row() + 1,
        look.said(),
        if in_control { ", in control" } else { "" },
    ));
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
            card.child(hatch(Cut::top_right(PLATE_CUT), theme.hair, theme.panel))
        })
        .child(plate(
            Cut::top_right(PLATE_CUT),
            plate_fill,
            Some(theme.ink),
        ))
        .child(
            icon_row(os, foreground)
                .opacity(0.8)
                .when(in_control, |row| row.child(glyph(Icon::Cursor, foreground))),
        )
        .child(name_label(name))
        .when(selected, |card| {
            card.child(brackets(accent_on_panel2(&theme)))
        })
}

/// The stand under the screen: a stem down from the middle, and a foot across its end.
fn stand(theme: Theme) -> impl IntoElement {
    div()
        .child(
            div()
                .absolute()
                .top_full()
                .left(relative(0.5))
                .w(px(1.))
                .h(px(STEM))
                .bg(theme.ink),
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
                .bg(theme.ink),
        )
}

#[cfg(test)]
mod tests {
    use gpui::Element;

    use super::*;
    use saseon::theme::{Look, Scheme};

    fn this_computer() -> BoardCardState {
        BoardCardState {
            id: ComputerId::from_claim("this").expect("a test id is valid"),
            name: "this-mac".into(),
            os: Os::Mac,
            cell: Cell::MIDDLE,
            look: CardLook::ThisComputer,
            in_control: false,
            selected: true,
        }
    }

    #[test]
    fn the_board_card_is_enabled_and_names_its_cell() {
        let mut node = accesskit::Node::new(Role::Button);

        card(this_computer(), Theme::new(&Scheme::SASEON, Look::Light))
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

        card(state, Theme::new(&Scheme::SASEON, Look::Light))
            .into_element()
            .write_a11y_info(&mut node);

        assert_eq!(
            node.label(),
            Some("this-mac, column E, row 3, offline, in control")
        );
        assert_eq!(node.toggled(), Some(Toggled::False));
    }
}
