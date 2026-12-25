//! The footer's button for the debug window.

use crate::shared::callback::Callback;
use saseon::IconName;
use saseon::draw::{Cut, focus_ring, focus_visible};
use saseon::theme::Theme;
use saseon::tooltip::{Placement, Tooltip};
use saseon::{
    App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    StatefulInteractiveElement as _, Styled as _, Toggled, Window, div,
    prelude::FluentBuilder as _, px, svg,
};

const SIZE: f32 = 28.;
const ICON_SIZE: f32 = 16.;

/// The draft's button that opens the debug window and closes it again: pressed in while the window is open. It is a stop
/// of the Tab key, and Enter and Space press it. The pointer or the keyboard focus on it names it above.
#[derive(IntoElement)]
pub(super) struct DebugButton {
    open: bool,
    on_toggle: Callback<ClickEvent>,
    theme: Theme,
}

impl DebugButton {
    pub(super) fn new(open: bool, on_toggle: Callback<ClickEvent>, theme: &Theme) -> Self {
        Self {
            open,
            on_toggle,
            theme: *theme,
        }
    }
}

impl RenderOnce for DebugButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            open,
            on_toggle,
            theme,
        } = self;
        // Kept under keys of their own, not the element's id, which they would share a scope with.
        let focus = window
            .use_keyed_state("debug-window-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let ring = focus_visible(&focus, window);
        let hovered = window.use_keyed_state("debug-window-hover", cx, |_, _| false);
        let named = *hovered.read(cx) || ring;
        div()
            .id("debug-window")
            .debug_selector(|| "debug-window".to_owned())
            .role(Role::Button)
            .aria_label("Debug window")
            .aria_toggled(if open { Toggled::True } else { Toggled::False })
            .group("debug-window")
            .track_focus(&focus.tab_stop(true))
            .relative()
            .cursor_pointer()
            // The draft pulls the icon's box 8px left, so the icon itself stands under the footer's text.
            .ml(px(-8.))
            .flex_none()
            .size(px(SIZE))
            .flex()
            .items_center()
            .justify_center()
            .on_hover(move |&on, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = on;
                    cx.notify();
                });
            })
            .on_click(move |event, window, cx| on_toggle(event, window, cx))
            .child(
                svg()
                    .path(IconName::Pulse.path())
                    .size(px(ICON_SIZE))
                    .flex_none()
                    .text_color(if open { theme.accent() } else { theme.muted() })
                    // The icon is what changes colour, so the hover is the button's but the style is the icon's. An
                    // open window keeps the accent.
                    .when(!open, |icon| {
                        icon.group_hover("debug-window", move |style| style.text_color(theme.ink()))
                    }),
            )
            .when(ring, |button| {
                button.child(focus_ring(Cut::default(), theme.ring()))
            })
            .when(named, |button| {
                button.child(Tooltip::new("Debug window").placement(Placement::Top))
            })
    }
}
