//! The draft's `Toggle` (`design/src/lib/components/Toggle.svelte`): a switch, 42 by 22.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::shared::a11y::disabled;
use crate::shared::theme::Theme;

const WIDTH: f32 = 42.;
const HEIGHT: f32 = 22.;
const KNOB: f32 = 12.;
/// How far the knob stands from the inside of the line, at the top and, while off, at the left. The draft's `translate-x`
/// of 4px; on, it is 25px.
const KNOB_TOP: f32 = 4.;
const KNOB_LEFT_OFF: f32 = 4.;
const KNOB_LEFT_ON: f32 = 25.;
/// The draft's `disabled:opacity-40`.
const DISABLED_OPACITY: f32 = 0.4;

/// The draft's Toggle. It does nothing yet: no press, no focus, no hover, and a screen reader is told it is disabled.
/// The slice that brings what it switches gives it its action. `.disabled(true)` is the draft's dimmed switch, which
/// stays dimmed after that.
#[derive(IntoElement)]
pub(crate) struct Toggle {
    label: SharedString,
    checked: bool,
    disabled: bool,
}

impl Toggle {
    /// `label` is what a screen reader says: the switch has no text of its own.
    pub(crate) fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            checked: false,
            disabled: false,
        }
    }

    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        switch(
            self.label,
            self.checked,
            self.disabled,
            *cx.global::<Theme>(),
        )
    }
}

fn switch(label: SharedString, checked: bool, dimmed: bool, theme: Theme) -> impl IntoElement {
    let knob = div()
        .debug_selector(|| "toggle-knob".to_owned())
        .absolute()
        .top(px(KNOB_TOP))
        .size(px(KNOB));
    let (line, fill, knob) = if checked {
        (
            theme.ink,
            theme.accent,
            knob.left(px(KNOB_LEFT_ON)).bg(theme.onaccent),
        )
    } else {
        (
            theme.hair,
            theme.panel,
            knob.left(px(KNOB_LEFT_OFF))
                .border_1()
                .border_color(theme.hair),
        )
    };
    disabled(
        div()
            .id(label.clone())
            .debug_selector(|| "toggle".to_owned())
            .role(Role::Switch)
            .aria_label(label)
            .aria_toggled(if checked {
                accesskit::Toggled::True
            } else {
                accesskit::Toggled::False
            })
            .relative()
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .border_1()
            .border_color(line)
            .bg(fill)
            .when(dimmed, |switch| switch.opacity(DISABLED_OPACITY))
            .child(knob),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Element, Pixels, Render, TestAppContext, VisualTestContext};

    use super::*;

    #[test]
    fn a_toggle_is_a_switch_named_by_its_label_and_reported_disabled() {
        for checked in [false, true] {
            let mut node = accesskit::Node::new(Role::Switch);

            switch("Share the clipboard".into(), checked, false, Theme::light())
                .into_element()
                .write_a11y_info(&mut node);

            assert_eq!(node.label(), Some("Share the clipboard"));
            assert_eq!(
                node.toggled(),
                Some(if checked {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                })
            );
            assert!(node.is_disabled(), "it does nothing yet");
        }
    }

    struct Probe {
        checked: bool,
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .absolute()
                .left(px(100.))
                .top(px(100.))
                .child(Toggle::new("Probe").checked(self.checked))
        }
    }

    fn drawn(cx: &mut TestAppContext, checked: bool) -> (Bounds<Pixels>, Bounds<Pixels>) {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = cx.add_window_view(|_, _| Probe { checked });
        window.run_until_parked();
        let mut window: VisualTestContext = window.clone();
        (
            window.debug_bounds("toggle").expect("the toggle is drawn"),
            window
                .debug_bounds("toggle-knob")
                .expect("the knob is drawn"),
        )
    }

    #[gpui::test]
    fn the_knob_stands_four_pixels_inside_the_line_when_off_and_twenty_five_when_on(
        cx: &mut TestAppContext,
    ) {
        // The line is 1px, so from the outside edge the knob is at 5 when off and 26 when on.
        for (checked, left) in [(false, 5.), (true, 26.)] {
            let (toggle, knob) = drawn(cx, checked);

            assert_eq!(toggle.size, gpui::size(px(42.), px(22.)));
            assert_eq!(knob.size, gpui::size(px(12.), px(12.)));
            assert_eq!(
                knob.origin - toggle.origin,
                gpui::point(px(left), px(5.)),
                "checked: {checked}"
            );
        }
    }
}
