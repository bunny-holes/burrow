use std::rc::Rc;

use burrow_domain::{ComputerId, Os};
use gpui::{
    AnyElement, App, ClickEvent, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled, Window, div,
    prelude::FluentBuilder, px, svg,
};

use super::card_face::{PLATE_CUT, icon_row, name_label};
use super::shelf_view::ShelfActions;
use crate::pages::desk::lib::os_name;
use crate::shared::a11y::disabled;
use crate::shared::assets::Icon;
use crate::shared::callback::Callback;
use crate::shared::draw::{
    Border, Cut, NewRing, edged_plate, empty_ring, focus_ring, focus_visible, live_ring,
};
use crate::shared::theme::Theme;
use crate::shared::ui::tip::{Tip, TipAt};

/// What the card says of the computer, as the draft's shelf does: new, ignored, or placed on the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShelfCardLook {
    /// Heard nearby and waiting to be placed or ignored.
    New,
    /// Ignored: greyed out in its place, and it can be taken back.
    Ignored,
    /// Placed on the board (slice 3): nothing is placed before that, so only the Library draws it.
    #[cfg_attr(
        not(debug_assertions),
        expect(
            dead_code,
            reason = "only the Library draws a placed computer until slice 3"
        )
    )]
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

/// The colours a look draws the card with.
struct Face {
    fill: Option<Hsla>,
    border: Border,
    /// The name's colour.
    name: Hsla,
    /// The system's glyph.
    icon: Hsla,
}

impl Face {
    fn of(look: ShelfCardLook, theme: Theme) -> Self {
        match look {
            ShelfCardLook::New => Self {
                fill: Some(theme.panel),
                border: Border::Solid(theme.accent),
                name: theme.ink,
                icon: theme.muted,
            },
            ShelfCardLook::Ignored => Self {
                fill: None,
                border: Border::Dashed(theme.hair),
                name: theme.hair,
                icon: theme.hair,
            },
            ShelfCardLook::Placed => Self {
                fill: None,
                border: Border::Dashed(theme.hair),
                name: theme.muted,
                icon: theme.muted,
            },
        }
    }
}

/// A computer heard nearby, as a card on the shelf. It fills the box its parent gives it; the buttons hang below.
/// Ignoring and taking that back work through `actions`; placing and undoing a place come later (slice 3), so those
/// buttons take no focus and no press, and are reported disabled. A working button names itself in a tip over it while
/// the pointer is on it or the keyboard has the focus; a drawn-only one has no tip, as it has no hover.
#[derive(IntoElement)]
pub(super) struct ShelfCardView {
    state: ShelfCardState,
    actions: Rc<ShelfActions>,
}

impl ShelfCardView {
    pub(super) fn new(state: ShelfCardState, actions: Rc<ShelfActions>) -> Self {
        Self { state, actions }
    }
}

impl RenderOnce for ShelfCardView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let ShelfCardState { id, name, os, look } = self.state;
        let face = Face::of(look, theme);
        // What the draft says to a screen reader: the name, the system, and where the computer stands.
        let label = SharedString::from(format!("{name}, {}, {}", os_name(os), look.said()));
        let key = SharedString::from(format!("shelf-card-{}", id.as_str()));
        let buttons = controls(look, &id, &name, theme, &self.actions);
        div()
            .id(key.clone())
            .relative()
            .size_full()
            .flex()
            .flex_col()
            // The plate's 1px border.
            .p(px(1.))
            .text_color(face.name)
            .debug_selector(|| key.to_string())
            .role(Role::Group)
            .aria_label(label)
            .child(edged_plate(
                Cut::top_right(PLATE_CUT),
                face.fill,
                Some(face.border),
            ))
            .child(icon_row(os, face.icon).child(ring(look, theme)))
            .child(name_label(name))
            .child(
                // Centred under the card, 5px below it.
                div()
                    .absolute()
                    .top_full()
                    .mt(px(5.))
                    .left_0()
                    .w_full()
                    .flex()
                    .justify_center()
                    .gap(px(4.))
                    .children(buttons),
            )
    }
}

/// The ring at the card's top right: new, empty (ignored) or live (placed).
fn ring(look: ShelfCardLook, theme: Theme) -> AnyElement {
    const SIZE: f32 = 14.;
    match look {
        ShelfCardLook::New => NewRing::new(SIZE, theme.accent).into_any_element(),
        ShelfCardLook::Ignored => empty_ring(SIZE, theme.hair).into_any_element(),
        ShelfCardLook::Placed => live_ring(SIZE, theme.muted).into_any_element(),
    }
}

/// One of the buttons under a card: a 28px square with a 15px icon.
struct Control {
    /// Names its debug selector: `shelf-{kind}-{id}`.
    kind: &'static str,
    label: String,
    /// The draft's `Tip` text, which floats over a working button while the pointer or the keyboard is on it.
    tip: &'static str,
    icon: Icon,
    /// The button's border; none keeps the space and draws nothing.
    line: Option<Hsla>,
    color: Hsla,
    /// Set for a button that is pressed on and off.
    toggled: Option<Toggled>,
}

/// The width of a button's border, `border_1`.
const BORDER: f32 = 1.;

/// What pressing a button does.
type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// A button under a card. With a `press` it is a stop of the Tab key and the keyboard's Enter and Space press it, with
/// a ring while the keyboard has the focus; without one it is drawn as the draft draws it and reported disabled.
#[derive(IntoElement)]
struct Button {
    id: ComputerId,
    control: Control,
    theme: Theme,
    press: Option<Press>,
}

impl Button {
    fn key(&self) -> SharedString {
        SharedString::from(format!("shelf-{}-{}", self.control.kind, self.id.as_str()))
    }

    /// Where the keyboard focus of this button is kept: not the element's id, which it would share a scope with.
    fn focus_key(&self) -> SharedString {
        SharedString::from(format!(
            "shelf-{}-focus-{}",
            self.control.kind,
            self.id.as_str()
        ))
    }

    /// Where the pointer's being on this button is kept: not the element's id or the focus key, which it would share a
    /// scope with.
    fn hover_key(&self) -> SharedString {
        SharedString::from(format!(
            "shelf-{}-hover-{}",
            self.control.kind,
            self.id.as_str()
        ))
    }

    /// The button without its focus, which needs the window.
    fn frame(&self) -> Stateful<gpui::Div> {
        let Control {
            kind: _,
            label,
            tip: _,
            icon,
            line,
            color,
            toggled,
        } = &self.control;
        let (theme, working) = (self.theme, self.press.is_some());
        let key = self.key();
        div()
            .id(key.clone())
            .debug_selector({
                let key = key.clone();
                move || key.to_string()
            })
            .role(Role::Button)
            .aria_label(label.clone())
            .when_some(*toggled, StatefulInteractiveElement::aria_toggled)
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .when_some(*line, Styled::border_color)
            .when(working, |button| button.group(key.clone()).cursor_pointer())
            .child(
                svg()
                    .path(icon.path())
                    .size(px(15.))
                    .text_color(*color)
                    // The icon is what changes colour, so the hover is the button's but the style is the icon's.
                    .when(working, |icon| {
                        icon.group_hover(key, move |style| style.text_color(theme.ink))
                    }),
            )
    }

    /// What a screen reader is told of the button.
    #[cfg(test)]
    fn reported(&self, node: &mut accesskit::Node) {
        use gpui::Element;

        if self.press.is_some() {
            self.frame().write_a11y_info(node);
        } else {
            disabled(self.frame()).write_a11y_info(node);
        }
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let frame = self.frame();
        let Some(press) = self.press.clone() else {
            return disabled(frame).into_any_element();
        };
        let focus = window
            .use_keyed_state(self.focus_key(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let ring = focus_visible(&focus, window);
        let hovered = window.use_keyed_state(self.hover_key(), cx, |_, _| false);
        let named = *hovered.read(cx) || ring;
        let tip = self.control.tip;
        frame
            .track_focus(&focus.tab_stop(true))
            .relative()
            .on_hover(move |&on, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = on;
                    cx.notify();
                });
            })
            // Enter and Space on the focused button arrive here as a click too.
            .on_click(move |_: &ClickEvent, window, cx| press(window, cx))
            .when(ring, |button| {
                // The ring stands off the border box, and an absolute child is placed from inside the border.
                button.child(
                    div()
                        .absolute()
                        .top(px(-BORDER))
                        .left(px(-BORDER))
                        .right(px(-BORDER))
                        .bottom(px(-BORDER))
                        .child(focus_ring(Cut::default(), self.theme.accent)),
                )
            })
            .when(named, |button| button.child(Tip::new(tip).at(TipAt::Top)))
            .into_any_element()
    }
}

/// Calls one of the shelf's actions with this computer's id.
fn pressing(
    actions: &Rc<ShelfActions>,
    id: &ComputerId,
    call: fn(&ShelfActions) -> &Callback<ComputerId>,
) -> Press {
    let (actions, id) = (Rc::clone(actions), id.clone());
    Rc::new(move |window, cx| call(&actions)(&id, window, cx))
}

/// The buttons of a card: what the draft offers for each look.
fn controls(
    look: ShelfCardLook,
    id: &ComputerId,
    name: &str,
    theme: Theme,
    actions: &Rc<ShelfActions>,
) -> Vec<Button> {
    let quiet = |kind, label: String, tip, icon, press| Button {
        id: id.clone(),
        control: Control {
            kind,
            label,
            tip,
            icon,
            line: None,
            color: theme.muted,
            toggled: None,
        },
        theme,
        press,
    };
    let ignore = pressing(actions, id, |actions| &actions.on_ignore);
    let restore = pressing(actions, id, |actions| &actions.on_restore);
    match look {
        ShelfCardLook::New => vec![
            quiet(
                "ignore",
                format!("Ignore {name}"),
                "Ignore",
                Icon::Close,
                Some(ignore),
            ),
            Button {
                id: id.clone(),
                control: Control {
                    kind: "place",
                    label: format!("Place {name}"),
                    tip: "Place",
                    icon: Icon::ArrowUp,
                    line: Some(theme.ink),
                    color: theme.ink,
                    toggled: Some(Toggled::False),
                },
                theme,
                press: None,
            },
        ],
        ShelfCardLook::Ignored => vec![quiet(
            "restore",
            format!("Restore {name}"),
            "Restore",
            Icon::Undo,
            Some(restore),
        )],
        ShelfCardLook::Placed => vec![quiet(
            "undo",
            format!("Undo placing {name}"),
            "Undo",
            Icon::Undo,
            None,
        )],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nothing_happens() -> Rc<ShelfActions> {
        Rc::new(ShelfActions {
            on_ignore: Box::new(|_, _, _| {}),
            on_restore: Box::new(|_, _, _| {}),
        })
    }

    #[test]
    fn place_and_undo_are_drawn_only() {
        let id = ComputerId::from_claim("pi").expect("a test id is valid");
        // What each button is called, and whether it is reported disabled: drawn only, with no action yet.
        let looks: [(ShelfCardLook, &[(&str, bool)]); 3] = [
            (
                ShelfCardLook::New,
                &[("Ignore pi-zero", false), ("Place pi-zero", true)],
            ),
            (ShelfCardLook::Ignored, &[("Restore pi-zero", false)]),
            (ShelfCardLook::Placed, &[("Undo placing pi-zero", true)]),
        ];
        for (look, expected) in looks {
            let buttons = controls(look, &id, "pi-zero", Theme::light(), &nothing_happens());

            let reported: Vec<(String, bool)> = buttons
                .iter()
                .map(|button| {
                    let mut node = accesskit::Node::new(Role::Button);
                    button.reported(&mut node);
                    (
                        node.label().unwrap_or_default().to_owned(),
                        node.is_disabled(),
                    )
                })
                .collect();
            let expected: Vec<(String, bool)> = expected
                .iter()
                .map(|&(label, disabled)| (label.to_owned(), disabled))
                .collect();
            assert_eq!(reported, expected, "{look:?}");
        }
    }
}
