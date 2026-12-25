//! The pieces of the settings page that are not a section: the port choice, the range box and the number fields. Every one is
//! drawn only (`design/UI.md`, "Porting the draft"): no press, no focus, no hover, and a screen reader is told it is
//! disabled.

use saseon::IconName;
use saseon::a11y::{disabled, static_text};
use saseon::label::Label;
use saseon::text::NO_VALUE;
use saseon::theme::{MONO, Theme};
use saseon::{
    AnyElement, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
    px, svg,
};

use super::settings_view::PortLook;

/// The height of a field, and of the box that says the range.
const BOX_HEIGHT: f32 = 38.;
/// The draft's `min-w-14`: the least a unit is wide.
const UNIT_MIN_WIDTH: f32 = 56.;
const RADIO_HEIGHT: f32 = 28.;
const RADIO_SIZE: f32 = 12.;
/// The draft's `tracking-[.08em]`.
const RADIO_SPACING_EM: f32 = 0.08;

/// The draft's radio group: Auto and Manual in one box, the one that is on filled with the plate. Neither is on while
/// the core has no port.
pub(super) fn port_choice(port: PortLook, theme: &Theme) -> impl IntoElement {
    div()
        .id("settings-port-choice")
        .role(Role::RadioGroup)
        .aria_label("Port")
        .ml_auto()
        .flex()
        .border_1()
        .border_color(theme.ink())
        .child(radio("Auto", matches!(port, PortLook::Auto { .. }), theme))
        .child(radio("Manual", matches!(port, PortLook::Manual(_)), theme))
}

pub(super) fn radio(label: &'static str, checked: bool, theme: &Theme) -> impl IntoElement {
    disabled(
        div()
            .id(label)
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_toggled(if checked {
                accesskit::Toggled::True
            } else {
                accesskit::Toggled::False
            })
            .flex()
            .items_center()
            .h(px(RADIO_HEIGHT))
            .px(px(12.))
            .font_family(MONO)
            .text_size(px(RADIO_SIZE))
            .font_weight(FontWeight::NORMAL)
            .line_height(px(18.))
            .when(checked, |radio| radio.bg(theme.plate()))
            .text_color(if checked {
                theme.onplate()
            } else {
                theme.muted()
            })
            .child(Label::new(label.to_uppercase()).letter_spacing(RADIO_SPACING_EM)),
    )
}

/// The box that says which ports Burrow takes in Auto: the range, or a dash while the core has none. Which one is free
/// is Burrow's business, so it has no control.
pub(super) fn range_box(port: PortLook, theme: &Theme) -> AnyElement {
    let text: SharedString = match port {
        PortLook::Auto { first, last } => format!("{first}\u{2013}{last}").into(),
        PortLook::Unknown | PortLook::Manual(_) => NO_VALUE.into(),
    };
    let range_box: Div = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(BOX_HEIGHT))
        .px(px(12.))
        .border_1()
        .border_color(theme.faint())
        .font_family(MONO)
        .text_size(px(14.))
        .line_height(px(21.))
        .text_color(theme.muted())
        .child(
            svg()
                .path(IconName::Port.path())
                .size(px(16.))
                .flex_none()
                .text_color(theme.muted()),
        )
        .child(text.clone());
    match port {
        // The draft's screen-reader-only words after the range.
        PortLook::Auto { .. } => range_box
            .id("settings-port-range")
            .role(Role::Group)
            .aria_label(SharedString::from(format!(
                "{text}: Burrow takes a free one of these, and the other computer finds it by itself"
            )))
            .into_any_element(),
        // The dash the box draws while the core has no port, read where it stands.
        PortLook::Unknown | PortLook::Manual(_) => {
            static_text("settings-port-range", text, range_box).into_any_element()
        }
    }
}

/// The box of a number: its value in the mono font, with no line on the right, where its unit stands. A value the core does
/// not know is an empty box.
pub(super) fn field(
    id: &'static str,
    name: &'static str,
    value: Option<u32>,
    theme: &Theme,
) -> impl IntoElement {
    disabled(
        div()
            .id(id)
            .role(Role::SpinButton)
            .aria_label(name)
            .when_some(value, |field, value| {
                field.aria_numeric_value(f64::from(value))
            })
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .h(px(BOX_HEIGHT))
            .px(px(10.))
            // The draft's `border-r-0`: the unit's own line closes the field.
            .border_t_1()
            .border_b_1()
            .border_l_1()
            .border_color(theme.ink())
            .bg(theme.panel())
            .font_family(MONO)
            .text_size(px(15.))
            .text_color(theme.ink())
            .children(value.map(|value| value.to_string())),
    )
}

/// A number field with its unit, as the draft's `num` snippet draws them but without the name over it: the field takes
/// what room is left. The unit's letters are decoration, so a screen reader does not read them.
pub(super) fn number_field(
    id: &'static str,
    name: &'static str,
    value: Option<u32>,
    unit: &str,
    theme: &Theme,
) -> impl IntoElement {
    div().flex().child(field(id, name, value, theme)).child(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_w(px(UNIT_MIN_WIDTH))
            .px(px(8.))
            .border_1()
            .border_color(theme.ink())
            .bg(theme.panel2())
            .child(Label::micro(unit).text_color(theme.muted())),
    )
}

/// A number field with the draft's small name over it. The name is also the field's accessible name, written as a
/// sentence; the line over the field draws it in capitals, as the draft does, and is read as the sentence.
pub(super) fn labelled_number(
    id: &'static str,
    name: &'static str,
    value: Option<u32>,
    unit: &str,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(static_text(
            format!("{id}-name"),
            name,
            Label::micro(name.to_uppercase()).text_color(theme.muted()),
        ))
        .child(number_field(id, name, value, unit, theme))
}
