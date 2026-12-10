use burrow_domain::Os;
use gpui::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, svg,
};

use crate::pages::desk::lib::{os_icon, os_name};
use crate::shared::a11y::disabled;
use crate::shared::assets::Icon;
use crate::shared::draw::{Corner, Cut, mark, plate};
use crate::shared::theme::{DISPLAY, MONO, Theme};

/// What the line says when the core does not know the value.
const NO_VALUE: &str = "\u{2014}";

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct InspectorState {
    pub(crate) name: SharedString,
    pub(crate) os: Os,
    /// Where it answers; none when the core does not know it.
    pub(crate) address: Option<SharedString>,
    /// How the link to it is protected; none when there is no secured link.
    pub(crate) encryption: Option<SharedString>,
    /// Whether it can be taken off the desk. The draft dims Remove for this computer.
    pub(crate) removable: bool,
}

const WIDTH: f32 = 260.;
/// The border's 1px and the draft's 20px of padding.
const PADDING: f32 = 21.;
const LINE_ICON: f32 = 15.;
const LINE_SIZE: f32 = 12.;
const REMOVE_SIZE: f32 = 44.;
/// What the draft's disabled button looks like: `.cmd:disabled`.
const DISABLED_OPACITY: f32 = 0.45;

/// The computer chosen on the board, in words: its name, system and address, how the link to it is protected, and the
/// button that takes it off the desk. Remove is drawn only: taking a computer off comes with the layout.
#[derive(IntoElement)]
pub(crate) struct InspectorView {
    state: InspectorState,
}

impl InspectorView {
    pub(crate) fn new(state: InspectorState) -> Self {
        Self { state }
    }
}

impl RenderOnce for InspectorView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let InspectorState {
            name,
            os,
            address,
            encryption,
            removable,
        } = self.state;
        div()
            .debug_selector(|| "inspector".into())
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .self_start()
            .gap(px(20.))
            .w(px(WIDTH))
            .p(px(PADDING))
            .child(plate(
                Cut::bottom_right(18.),
                Some(theme.panel),
                Some(theme.ink),
            ))
            .child(mark(Corner::TopLeft, theme.hair))
            .child(mark(Corner::TopRight, theme.hair))
            .child(mark(Corner::BottomLeft, theme.hair))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(heading(name, theme))
                    .child(address_line(os, address, theme))
                    .child(encryption_line(encryption, theme)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(remove_button(removable, theme)),
            )
    }
}

fn heading(name: SharedString, theme: Theme) -> impl IntoElement {
    div()
        .id("inspector-name")
        .role(Role::Heading)
        .aria_level(3)
        .aria_label(name.clone())
        .truncate()
        .font_family(DISPLAY)
        .text_size(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(32.5))
        .text_color(theme.ink)
        .child(name)
}

/// A line under the name: an icon and a value in the mono font.
fn line(icon: Icon, text: SharedString, color: gpui::Hsla) -> gpui::Div {
    div()
        .mt(px(4.))
        .flex()
        .items_center()
        .gap(px(8.))
        .font_family(MONO)
        .text_size(px(LINE_SIZE))
        .font_weight(FontWeight::NORMAL)
        .line_height(px(LINE_SIZE * 1.5))
        .text_color(color)
        .child(
            svg()
                .path(icon.path())
                .size(px(LINE_ICON))
                .flex_none()
                .text_color(color),
        )
        .child(div().truncate().child(text))
}

fn address_line(os: Os, address: Option<SharedString>, theme: Theme) -> impl IntoElement {
    let address = address.unwrap_or_else(|| NO_VALUE.into());
    line(os_icon(os), address.clone(), theme.muted)
        .id("inspector-address")
        .role(Role::Label)
        .aria_label(SharedString::from(format!("{}, {address}", os_name(os))))
}

/// Ink when a link is secured, muted when none is.
fn encryption_line(encryption: Option<SharedString>, theme: Theme) -> impl IntoElement {
    let color = if encryption.is_some() {
        theme.ink
    } else {
        theme.muted
    };
    let how = encryption.unwrap_or_else(|| NO_VALUE.into());
    line(Icon::Lock, how.clone(), color)
        .id("inspector-encryption")
        .role(Role::Label)
        .aria_label(SharedString::from(format!("Encryption: {how}")))
}

/// Taking the computer off the desk. Drawn only: no press, no focus, no hover, no tip, and reported disabled.
fn remove_button(removable: bool, theme: Theme) -> impl IntoElement {
    disabled(
        div()
            .id("inspector-remove")
            .debug_selector(|| "inspector-remove".into())
            .role(Role::Button)
            .aria_label("Remove from layout")
            .relative()
            .ml_auto()
            .flex_none()
            .size(px(REMOVE_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme.ink)
            .when(!removable, |button| button.opacity(DISABLED_OPACITY))
            .child(plate(
                Cut::bottom_right(9.),
                Some(theme.panel),
                Some(theme.ink),
            ))
            .child(
                svg()
                    .path(Icon::Trash.path())
                    .size(px(20.))
                    .text_color(theme.ink),
            ),
    )
}

#[cfg(test)]
mod tests {
    use gpui::Element;

    use super::*;

    #[test]
    fn remove_is_drawn_only() {
        let mut node = accesskit::Node::new(Role::Button);

        remove_button(true, Theme::light())
            .into_element()
            .write_a11y_info(&mut node);

        assert!(node.is_disabled());
        assert_eq!(node.label(), Some("Remove from layout"));
    }
}
