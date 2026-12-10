use burrow_domain::{Cell, ComputerId, Os};
use gpui::{
    App, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div, prelude::FluentBuilder,
    px, relative, svg,
};

use crate::pages::desk::lib::os_icon;
use crate::shared::a11y::disabled;
use crate::shared::assets::Icon;
use crate::shared::draw::{Cut, hatch, plate};
use crate::shared::theme::{DISPLAY, Theme};

/// What the plate says, as in the draft: orange is this computer, white is connected, hatched is offline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CardLook {
    ThisComputer,
    /// Nothing is connected before slice 2, so only the Library draws it.
    #[cfg_attr(
        not(debug_assertions),
        expect(
            dead_code,
            reason = "only the Library draws a connected computer until slice 2"
        )
    )]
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

/// How much each corner of the plate is cut: the draft's `cut-tr-11`.
const PLATE_CUT: f32 = 11.;
/// The icon row: 8px in from the sides, 6px down, 14px high.
const ICON_SIZE: f32 = 14.;
const NAME_SIZE: f32 = 17.;
/// The stand under the screen: a 9px stem and a 30px foot.
pub(super) const STEM: f32 = 9.;
const FOOT: f32 = 30.;
/// Selection brackets: four corners, each two bars of 9 by 1.5, standing 6px outside the card.
const BRACKET_LENGTH: f32 = 9.;
const BRACKET_WIDTH: f32 = 1.5;
const BRACKET_REACH: f32 = 6.;

/// A computer on the board, drawn as a screen on a stand. It fills the box its parent gives it; the stand hangs
/// below. It is drawn only: choosing, dragging and the arrow keys come with moving computers, so it takes no focus
/// and no press, and is reported disabled.
#[derive(IntoElement)]
pub(super) struct BoardCardView {
    state: BoardCardState,
}

impl BoardCardView {
    pub(super) fn new(state: BoardCardState) -> Self {
        Self { state }
    }
}

impl RenderOnce for BoardCardView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        card(self.state, *cx.global::<Theme>())
    }
}

/// The card: its plate, icons and name, the stand under it and, when chosen, the brackets around it.
fn card(state: BoardCardState, theme: Theme) -> impl IntoElement {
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
    disabled(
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
            .child(icon_row(os, in_control, foreground))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(4.))
                    .pb(px(8.))
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .font_family(DISPLAY)
                            .text_size(px(NAME_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(NAME_SIZE * 1.25))
                            .child(name),
                    ),
            )
            .child(stand(theme))
            .when(selected, |card| card.child(brackets(theme))),
    )
}

/// The system's glyph at the left; at the right a cursor, when this computer's own mouse and keyboard are in use.
fn icon_row(os: Os, in_control: bool, color: Hsla) -> impl IntoElement {
    let glyph = |icon: Icon| {
        svg()
            .path(icon.path())
            .size(px(ICON_SIZE))
            .flex_none()
            .text_color(color)
    };
    div()
        .flex()
        .flex_none()
        .items_start()
        .justify_between()
        .h(px(20.))
        .px(px(8.))
        .pt(px(6.))
        .opacity(0.8)
        .child(glyph(os_icon(os)))
        .when(in_control, |row| row.child(glyph(Icon::Cursor)))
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

/// Four accent corners 6px outside the card: the draft's `brackets`.
fn brackets(theme: Theme) -> impl IntoElement {
    let bar =
        |width: f32, height: f32| div().absolute().w(px(width)).h(px(height)).bg(theme.accent);
    let across = || bar(BRACKET_LENGTH, BRACKET_WIDTH);
    let down = || bar(BRACKET_WIDTH, BRACKET_LENGTH);
    div()
        .absolute()
        .top(px(-BRACKET_REACH))
        .left(px(-BRACKET_REACH))
        .right(px(-BRACKET_REACH))
        .bottom(px(-BRACKET_REACH))
        .child(across().top_0().left_0())
        .child(down().top_0().left_0())
        .child(across().top_0().right_0())
        .child(down().top_0().right_0())
        .child(across().bottom_0().right_0())
        .child(down().bottom_0().right_0())
        .child(across().bottom_0().left_0())
        .child(down().bottom_0().left_0())
}

#[cfg(test)]
mod tests {
    use gpui::Element;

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
        }
    }

    #[test]
    fn the_board_card_is_drawn_only() {
        let mut node = accesskit::Node::new(Role::Button);

        card(this_computer(), Theme::light())
            .into_element()
            .write_a11y_info(&mut node);

        assert!(node.is_disabled());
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

        card(state, Theme::light())
            .into_element()
            .write_a11y_info(&mut node);

        assert_eq!(
            node.label(),
            Some("this-mac, column E, row 3, offline, in control")
        );
        assert_eq!(node.toggled(), Some(Toggled::False));
    }
}
