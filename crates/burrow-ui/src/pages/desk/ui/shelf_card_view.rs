use std::rc::Rc;

use crate::shared::callback::Callback;
use burrow_domain::{ComputerId, Os};
use saseon::IconName;
use saseon::draw::{
    Border, Cut, NewRing, edged_plate, empty_ring, focus_ring, focus_visible, live_ring,
};
use saseon::theme::Theme;
use saseon::tooltip::{Placement, Tooltip};
use saseon::{
    AnyElement, App, ClickEvent, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled,
    Toggled, Window, div, prelude::FluentBuilder, px, svg,
};

use super::card_face::{PLATE_CUT, brackets, icon_row, name_label};
use super::shelf_view::ShelfActions;
use crate::pages::desk::lib::os_name;

/// What the card says of the computer, as the draft's shelf does: new, ignored, or placed on the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShelfCardLook {
    /// Heard nearby and waiting to be placed or ignored.
    New,
    /// Ignored: greyed out in its place, and it can be taken back.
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
    fn of(look: ShelfCardLook, theme: &Theme) -> Self {
        match look {
            ShelfCardLook::New => Self {
                fill: Some(theme.panel()),
                border: Border::Solid(theme.accent()),
                name: theme.ink(),
                icon: theme.muted(),
            },
            ShelfCardLook::Ignored => Self {
                fill: None,
                border: Border::Dashed(theme.hair()),
                name: theme.muted(),
                icon: theme.hair(),
            },
            ShelfCardLook::Placed => Self {
                fill: None,
                border: Border::Dashed(theme.hair()),
                name: theme.muted(),
                icon: theme.muted(),
            },
        }
    }
}

/// A computer heard nearby, as a card on the shelf. It fills the box its parent gives it; the buttons hang below.
/// Every button works through `actions`: each is a stop of the Tab key, Enter and Space press it, and it names itself in
/// a tip over it while the pointer is on it or the keyboard has the focus. A card whose computer is being placed
/// (`picked`) stands in the draft's brackets, and its Place button says Cancel.
#[derive(IntoElement)]
pub(super) struct ShelfCardView {
    state: ShelfCardState,
    actions: Rc<ShelfActions>,
    picked: bool,
    dragging: bool,
}

impl ShelfCardView {
    pub(super) fn new(
        state: ShelfCardState,
        actions: Rc<ShelfActions>,
        picked: bool,
        dragging: bool,
    ) -> Self {
        Self {
            state,
            actions,
            picked,
            dragging,
        }
    }
}

impl RenderOnce for ShelfCardView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let ShelfCardState { id, name, os, look } = self.state;
        let face = Face::of(look, &theme);
        // What the draft says to a screen reader: the name, the system, and where the computer stands.
        let label = SharedString::from(format!("{name}, {}, {}", os_name(os), look.said()));
        let key = SharedString::from(format!("shelf-card-{}", id.as_str()));
        let buttons = controls(look, self.picked, &id, &name, &theme, &self.actions);
        let plate = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            // The plate's 1px border.
            .p(px(1.))
            .text_color(face.name)
            .when(look == ShelfCardLook::New, |plate| {
                plate
                    .cursor_grab()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        (self.actions.on_drag)(&id, window, cx);
                    })
            })
            .when(self.dragging, |plate| plate.opacity(0.4))
            .child(edged_plate(
                Cut::top_right(PLATE_CUT),
                face.fill,
                Some(face.border),
            ))
            .child(icon_row(os, face.icon).child(ring(look, &theme)))
            .child(name_label(name));
        div()
            .id(key.clone())
            .debug_selector(|| key.to_string())
            .role(Role::Group)
            .aria_label(label)
            .relative()
            .size_full()
            .child(plate)
            .when(self.picked || self.dragging, |card| {
                card.child(brackets(theme.accent()))
            })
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
fn ring(look: ShelfCardLook, theme: &Theme) -> AnyElement {
    const SIZE: f32 = 14.;
    match look {
        ShelfCardLook::New => NewRing::new(SIZE, theme.accent()).into_any_element(),
        ShelfCardLook::Ignored => empty_ring(SIZE, theme.muted()).into_any_element(),
        ShelfCardLook::Placed => live_ring(SIZE, theme.muted()).into_any_element(),
    }
}

/// One of the buttons under a card: a 28px square with a 15px icon.
struct Control {
    /// Names its debug selector: `shelf-{kind}-{id}`.
    kind: &'static str,
    label: String,
    /// The draft's `Tip` text, which floats over the button while the pointer or the keyboard is on it.
    tip: &'static str,
    icon: IconName,
    /// The button's border; none keeps the space and draws nothing.
    line: Option<Hsla>,
    /// What the button is filled with; none shows what is behind it.
    fill: Option<Hsla>,
    color: Hsla,
    /// What changes under the pointer.
    hover: Hover,
    /// Set for a button that is pressed on and off.
    toggled: Option<Toggled>,
}

/// What a button changes to under the pointer.
#[derive(Clone, Copy)]
struct Hover {
    fill: Option<Hsla>,
    line: Option<Hsla>,
    /// The icon's colour.
    color: Hsla,
}

impl Hover {
    /// The button's own style under the pointer: its fill and border. The icon is not the button's, and changes through
    /// the group.
    fn style(self, style: StyleRefinement) -> StyleRefinement {
        let style = match self.fill {
            Some(fill) => style.bg(fill),
            None => style,
        };
        match self.line {
            Some(line) => style.border_color(line),
            None => style,
        }
    }
}

impl Control {
    /// A button that says little: no border or fill, a muted icon that turns ink under the pointer.
    fn quiet(
        kind: &'static str,
        label: String,
        tip: &'static str,
        icon: IconName,
        theme: &Theme,
    ) -> Self {
        Self {
            kind,
            label,
            tip,
            icon,
            line: None,
            fill: None,
            color: theme.muted(),
            hover: Hover {
                fill: None,
                line: None,
                color: theme.ink(),
            },
            toggled: None,
        }
    }

    /// The Place button, which is pressed on while its computer is being placed: ink-lined and filling with the panel's
    /// step under the pointer, or orange throughout and a step darker under it.
    fn place(name: &str, picked: bool, theme: &Theme) -> Self {
        let (label, tip) = if picked {
            ("Cancel".to_owned(), "Cancel")
        } else {
            (format!("Place {name}"), "Place")
        };
        let (line, fill, color, hover, toggled) = if picked {
            let darker = theme.hover(theme.accent());
            (
                theme.accent(),
                Some(theme.accent()),
                theme.onaccent(),
                Hover {
                    fill: Some(darker),
                    line: Some(darker),
                    color: theme.onaccent(),
                },
                Toggled::True,
            )
        } else {
            (
                theme.ink(),
                None,
                theme.ink(),
                Hover {
                    fill: Some(theme.panel2()),
                    line: None,
                    color: theme.ink(),
                },
                Toggled::False,
            )
        };
        Self {
            kind: "place",
            label,
            tip,
            icon: IconName::ArrowUp,
            line: Some(line),
            fill,
            color,
            hover,
            toggled: Some(toggled),
        }
    }
}

/// The width of a button's border, `border_1`.
const BORDER: f32 = 1.;

/// What pressing a button does.
type Press = Rc<dyn Fn(&mut Window, &mut App)>;

/// A button under a card. It is a stop of the Tab key and the keyboard's Enter and Space press it, with a ring while
/// the keyboard has the focus.
#[derive(IntoElement)]
struct Button {
    id: ComputerId,
    control: Control,
    theme: Theme,
    press: Press,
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
    fn frame(&self) -> Stateful<saseon::Div> {
        let Control {
            kind: _,
            label,
            tip: _,
            icon,
            line,
            fill,
            color,
            hover,
            toggled,
        } = &self.control;
        let hover = *hover;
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
            .when_some(*fill, Styled::bg)
            .group(key.clone())
            .cursor_pointer()
            .hover(move |style| hover.style(style))
            .child(
                svg()
                    .path(icon.path())
                    .size(px(15.))
                    .text_color(*color)
                    // The icon is what changes colour, so the hover is the button's but the style is the icon's.
                    .group_hover(key, move |style| style.text_color(hover.color)),
            )
    }

    /// What a screen reader is told of the button.
    #[cfg(test)]
    fn reported(&self, node: &mut accesskit::Node) {
        use saseon::Element;

        self.frame().write_a11y_info(node);
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let frame = self.frame();
        let press = self.press.clone();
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
                        .child(focus_ring(Cut::default(), self.theme.ring())),
                )
            })
            .when(named, |button| {
                button.child(Tooltip::new(tip).placement(Placement::Top))
            })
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
    picked: bool,
    id: &ComputerId,
    name: &str,
    theme: &Theme,
    actions: &Rc<ShelfActions>,
) -> Vec<Button> {
    let button = |control, press| Button {
        id: id.clone(),
        control,
        theme: *theme,
        press,
    };
    match look {
        ShelfCardLook::New => vec![
            button(
                Control::quiet(
                    "ignore",
                    format!("Ignore {name}"),
                    "Ignore",
                    IconName::Close,
                    theme,
                ),
                pressing(actions, id, |actions| &actions.on_ignore),
            ),
            button(
                Control::place(name, picked, theme),
                pressing(actions, id, |actions| &actions.on_place),
            ),
        ],
        ShelfCardLook::Ignored => vec![button(
            Control::quiet(
                "restore",
                format!("Restore {name}"),
                "Restore",
                IconName::Undo,
                theme,
            ),
            pressing(actions, id, |actions| &actions.on_restore),
        )],
        ShelfCardLook::Placed => vec![button(
            Control::quiet(
                "undo",
                format!("Undo placing {name}"),
                "Undo",
                IconName::Undo,
                theme,
            ),
            pressing(actions, id, |actions| &actions.on_undo),
        )],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

    fn nothing_happens() -> Rc<ShelfActions> {
        Rc::new(ShelfActions {
            on_drag: Box::new(|_, _, _| {}),
            on_ignore: Box::new(|_, _, _| {}),
            on_restore: Box::new(|_, _, _| {}),
            on_place: Box::new(|_, _, _| {}),
            on_undo: Box::new(|_, _, _| {}),
        })
    }

    /// A look, whether its computer is being placed, and the buttons it has with whether each is pressed on.
    type Expected<'a> = (ShelfCardLook, bool, &'a [(&'a str, Option<Toggled>)]);

    #[test]
    fn every_button_under_a_card_works() {
        let id = ComputerId::from_claim("pi").expect("a test id is valid");
        // What each button is called and whether it is pressed on; none is reported disabled.
        let looks: [Expected; 4] = [
            (
                ShelfCardLook::New,
                false,
                &[
                    ("Ignore pi-zero", None),
                    ("Place pi-zero", Some(Toggled::False)),
                ],
            ),
            (
                ShelfCardLook::New,
                true,
                &[("Ignore pi-zero", None), ("Cancel", Some(Toggled::True))],
            ),
            (ShelfCardLook::Ignored, false, &[("Restore pi-zero", None)]),
            (
                ShelfCardLook::Placed,
                false,
                &[("Undo placing pi-zero", None)],
            ),
        ];
        for (look, picked, expected) in looks {
            let buttons = controls(
                look,
                picked,
                &id,
                "pi-zero",
                &Theme::new(&Scheme::SASEON, ThemeMode::Light),
                &nothing_happens(),
            );

            let reported: Vec<(String, bool, Option<Toggled>)> = buttons
                .iter()
                .map(|button| {
                    let mut node = accesskit::Node::new(Role::Button);
                    button.reported(&mut node);
                    (
                        node.label().unwrap_or_default().to_owned(),
                        node.is_disabled(),
                        node.toggled(),
                    )
                })
                .collect();
            let expected: Vec<(String, bool, Option<Toggled>)> = expected
                .iter()
                .map(|&(label, toggled)| (label.to_owned(), false, toggled))
                .collect();
            assert_eq!(reported, expected, "{look:?}, picked: {picked}");
        }
    }
}
