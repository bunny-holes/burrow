//! The pointer window's view.

use crate::shared::callback::Callback;
use gpui::{
    App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, Size, StatefulInteractiveElement as _, Styled as _, Window, div, px, size,
};
use saseon::WindowBorder;
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::draw::Cut;
use saseon::theme::{SANS, Theme};

/// The window's width, which fits the line of a long computer name in two lines.
const WIDTH: f32 = 280.;

/// The room round the content and between the line and the button.
const PADDING: f32 = 16.;

/// The edge the window's plate draws, inside which the view stands.
const LINE: f32 = 1.;

/// The window's top right corner is cut this much, as the debug window's.
const CUT: f32 = 14.;

/// The line's text, as the pairing dialog's line under its title.
const LINE_SIZE: f32 = 14.;
const LINE_HEIGHT: f32 = 21.;

/// The line takes two lines at most: a longer computer name ends in an ellipsis.
const LINES: usize = 2;
const TEXT_HEIGHT: f32 = LINES as f32 * LINE_HEIGHT;

/// saseon's button, as tall as a row the hand reaches.
const BUTTON_HEIGHT: f32 = 36.;

/// The size of the pointer window, which shows only this view.
pub(crate) const POINTER_WINDOW_SIZE: Size<Pixels> = size(
    px(WIDTH),
    px(2. * LINE + 2. * PADDING + TEXT_HEIGHT + PADDING + BUTTON_HEIGHT),
);

/// The pointer window's edge, which saseon's root draws round the view: cut at the top right and with no marks.
pub(crate) fn pointer_border(border: WindowBorder) -> WindowBorder {
    border.cut(Cut::top_right(CUT)).marks(false)
}

/// Where the mouse and keyboard are while they are not this computer's own, already written for people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PointerState {
    pub(crate) line: SharedString,
}

/// What the pointer window tells its owner.
pub(crate) struct PointerActions {
    pub(crate) on_bring_back: Callback<ClickEvent>,
}

/// A small plate over every other window while the mouse and keyboard are away from their own computer: where they are,
/// and the button that brings them back. On the computer the pointer was sent to, the pointer is there to press it;
/// on the computer it came from, it is there whenever the capture lets the pointer go astray.
#[derive(IntoElement)]
pub(crate) struct PointerView {
    pub(crate) state: PointerState,
    pub(crate) actions: PointerActions,
}

impl RenderOnce for PointerView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let Self { state, actions } = self;
        let on_bring_back = actions.on_bring_back;
        div()
            .id("pointer")
            .role(Role::Dialog)
            .aria_label("Pointer")
            .debug_selector(|| "pointer".into())
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(PADDING))
            .p(px(PADDING))
            .text_color(theme.ink())
            .child(static_text(
                "pointer-line",
                state.line.clone(),
                div()
                    .h(px(TEXT_HEIGHT))
                    .font_family(SANS)
                    .text_size(px(LINE_SIZE))
                    .line_height(px(LINE_HEIGHT))
                    .line_clamp(LINES)
                    .text_ellipsis()
                    .child(state.line),
            ))
            .child(
                Button::new("bring-pointer-back", "Bring the pointer back")
                    .primary()
                    .on_click(move |event, window, cx| on_bring_back(event, window, cx)),
            )
    }
}
