use burrow_domain::{ComputerId, Os};
use gpui::{
    AnyElement, App, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div, prelude::FluentBuilder,
    px, svg,
};

use super::card_face::{PLATE_CUT, icon_row, name_label};
use crate::pages::desk::lib::os_name;
use crate::shared::a11y::disabled;
use crate::shared::assets::Icon;
use crate::shared::draw::{Border, Cut, edged_plate, empty_ring, live_ring, new_ring};
use crate::shared::theme::Theme;

/// What the card says of the computer, as the draft's shelf does: new, ignored, or placed on the board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShelfCardLook {
    /// Heard nearby and waiting to be placed or ignored.
    New,
    /// Ignored (U4d): nothing is ignored before that, so only the Library draws it.
    #[cfg_attr(
        not(debug_assertions),
        expect(
            dead_code,
            reason = "only the Library draws an ignored computer until U4d"
        )
    )]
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

/// A computer heard nearby, as a card on the shelf. It fills the box its parent gives it; the buttons hang below. It is
/// drawn only: ignoring, placing and taking back come later (U4d, slice 3), so its buttons take no focus and no press,
/// and are reported disabled.
#[derive(IntoElement)]
pub(super) struct ShelfCardView {
    state: ShelfCardState,
}

impl ShelfCardView {
    pub(super) fn new(state: ShelfCardState) -> Self {
        Self { state }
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
        let buttons = controls(look, &id, &name, theme);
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
        ShelfCardLook::New => new_ring(SIZE, theme.accent).into_any_element(),
        ShelfCardLook::Ignored => empty_ring(SIZE, theme.hair).into_any_element(),
        ShelfCardLook::Placed => live_ring(SIZE, theme.muted).into_any_element(),
    }
}

/// One of the buttons under a card: a 28px square with a 15px icon.
struct Control {
    /// Names its debug selector: `shelf-{kind}-{id}`.
    kind: &'static str,
    label: String,
    icon: Icon,
    /// The button's border; none keeps the space and draws nothing.
    line: Option<Hsla>,
    color: Hsla,
    /// Set for a button that is pressed on and off.
    toggled: Option<Toggled>,
}

fn control(id: &ComputerId, control: Control) -> impl IntoElement + use<> {
    let Control {
        kind,
        label,
        icon,
        line,
        color,
        toggled,
    } = control;
    let key = SharedString::from(format!("shelf-{kind}-{}", id.as_str()));
    disabled(
        div()
            .id(key.clone())
            .debug_selector(|| key.to_string())
            .role(Role::Button)
            .aria_label(label)
            .when_some(toggled, StatefulInteractiveElement::aria_toggled)
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .when_some(line, Styled::border_color)
            .child(svg().path(icon.path()).size(px(15.)).text_color(color)),
    )
}

/// The buttons of a card: what the draft offers for each look.
fn controls(
    look: ShelfCardLook,
    id: &ComputerId,
    name: &str,
    theme: Theme,
) -> Vec<impl IntoElement + use<>> {
    let quiet = |kind, label: String, icon| {
        control(
            id,
            Control {
                kind,
                label,
                icon,
                line: None,
                color: theme.muted,
                toggled: None,
            },
        )
    };
    match look {
        ShelfCardLook::New => vec![
            quiet("ignore", format!("Ignore {name}"), Icon::Close),
            control(
                id,
                Control {
                    kind: "place",
                    label: format!("Place {name}"),
                    icon: Icon::ArrowUp,
                    line: Some(theme.ink),
                    color: theme.ink,
                    toggled: Some(Toggled::False),
                },
            ),
        ],
        ShelfCardLook::Ignored => vec![quiet("restore", format!("Restore {name}"), Icon::Undo)],
        ShelfCardLook::Placed => vec![quiet("undo", format!("Undo placing {name}"), Icon::Undo)],
    }
}

#[cfg(test)]
mod tests {
    use gpui::Element;

    use super::*;

    #[test]
    fn the_shelf_buttons_are_drawn_only() {
        let id = ComputerId::from_claim("pi").expect("a test id is valid");
        let looks: [(ShelfCardLook, &[&str]); 3] = [
            (ShelfCardLook::New, &["Ignore pi-zero", "Place pi-zero"]),
            (ShelfCardLook::Ignored, &["Restore pi-zero"]),
            (ShelfCardLook::Placed, &["Undo placing pi-zero"]),
        ];
        for (look, names) in looks {
            let nodes: Vec<accesskit::Node> = controls(look, &id, "pi-zero", Theme::light())
                .into_iter()
                .map(|button| {
                    let mut node = accesskit::Node::new(Role::Button);
                    button.into_element().write_a11y_info(&mut node);
                    node
                })
                .collect();

            assert!(
                nodes.iter().all(accesskit::Node::is_disabled),
                "{look:?}: every button is reported disabled"
            );
            let labels: Vec<_> = nodes.iter().filter_map(accesskit::Node::label).collect();
            assert_eq!(labels, names, "{look:?}");
        }
    }
}
