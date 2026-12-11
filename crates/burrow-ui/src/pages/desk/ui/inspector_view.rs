use burrow_domain::Os;
use gpui::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, svg,
};
use saseon::a11y::disabled;
use saseon::assets::Icon;
use saseon::draw::{Corner, Cut, marks_inside_plate, plate};
use saseon::text::NO_VALUE;
use saseon::theme::{DISPLAY, MONO, Theme};

use crate::pages::desk::lib::{os_icon, os_name};

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct InspectorState {
    pub(crate) name: SharedString,
    pub(crate) os: Os,
    /// Where it answers; none when the core does not know it.
    pub(crate) address: Option<SharedString>,
    /// How the link to it is protected; none when there is no secured link.
    pub(crate) encryption: Option<SharedString>,
    /// The computer that arranges the two, when that is the other one: the card does not move here, and Remove ends
    /// the pairing instead.
    pub(crate) arranged_on: Option<SharedString>,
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
            arranged_on,
            removable,
        } = self.state;
        let ends_pairing = arranged_on.is_some();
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
            .child(marks_inside_plate(
                &[Corner::TopLeft, Corner::TopRight, Corner::BottomLeft],
                theme.hair,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(heading(name, theme))
                    .child(address_line(os, address, theme))
                    .child(encryption_line(encryption, theme))
                    .child(arranged_line(arranged_on, theme)),
            )
            .child(div().flex().items_center().gap(px(8.)).child(remove_button(
                removable,
                ends_pairing,
                theme,
            )))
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

/// Why the card does not move here: the other computer arranges the two. The line is kept for every computer, hidden
/// when none arranges it elsewhere, so choosing another moves nothing.
fn arranged_line(arranged_on: Option<SharedString>, theme: Theme) -> impl IntoElement {
    let shown = arranged_on.is_some();
    let on = arranged_on.unwrap_or_default();
    line(
        Icon::Layout,
        SharedString::from(format!("Arranged on {on}")),
        theme.muted,
    )
    .id("inspector-arranged")
    .debug_selector(|| "inspector-arranged".into())
    .map(|line| {
        if shown {
            line.role(Role::Label)
                .aria_label(SharedString::from(format!("Arranged on {on}")))
        } else {
            line.invisible()
        }
    })
}

/// Taking the computer off the desk, or for one arranged on the other computer, ending the pairing. Drawn only: no
/// press, no focus, no hover, no tip, and reported disabled.
fn remove_button(removable: bool, ends_pairing: bool, theme: Theme) -> impl IntoElement {
    disabled(
        div()
            .id("inspector-remove")
            .debug_selector(|| "inspector-remove".into())
            .role(Role::Button)
            .aria_label(if ends_pairing {
                "End pairing"
            } else {
                "Remove from layout"
            })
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
    use saseon::theme::{Look, Scheme};

    #[test]
    fn remove_is_drawn_only() {
        let mut node = accesskit::Node::new(Role::Button);

        remove_button(true, false, Theme::new(&Scheme::SASEON, Look::Light))
            .into_element()
            .write_a11y_info(&mut node);

        assert!(node.is_disabled());
        assert_eq!(node.label(), Some("Remove from layout"));
    }

    #[test]
    fn remove_ends_the_pairing_of_a_computer_arranged_on_the_other() {
        let mut node = accesskit::Node::new(Role::Button);

        remove_button(true, true, Theme::new(&Scheme::SASEON, Look::Light))
            .into_element()
            .write_a11y_info(&mut node);

        assert_eq!(node.label(), Some("End pairing"));
    }
}
