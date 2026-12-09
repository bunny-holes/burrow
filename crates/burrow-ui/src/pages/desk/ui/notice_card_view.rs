use burrow_domain::NoticeKind;
use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, svg,
};

use crate::shared::assets::Icon;
use crate::shared::draw::{Cut, new_ring, plate};
use crate::shared::theme::{DISPLAY, MONO, Theme};

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct NoticeCardState {
    /// The same news again has a new number, so the screen can tell it from the one it already showed.
    pub(crate) number: u64,
    pub(crate) name: SharedString,
    pub(crate) kind: NoticeKind,
}

type Callback<Event> = Box<dyn Fn(&Event, &mut Window, &mut App)>;

pub(crate) struct NoticeCardActions {
    pub(crate) on_press: Callback<ClickEvent>,
    /// Told whether the pointer is over the notice now.
    pub(crate) on_hover: Callback<bool>,
}

/// News from outside, said over the window's top right. It floats, so it moves nothing under it.
#[derive(IntoElement)]
pub(crate) struct NoticeCardView {
    state: NoticeCardState,
    actions: NoticeCardActions,
}

impl NoticeCardView {
    pub(crate) fn new(state: NoticeCardState, actions: NoticeCardActions) -> Self {
        Self { state, actions }
    }
}

impl RenderOnce for NoticeCardView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let NoticeCardState { name, kind, .. } = self.state;
        let NoticeCardActions { on_press, on_hover } = self.actions;
        let line = SharedString::from(line(kind).to_uppercase());
        let label = SharedString::from(say(kind, &name));
        div()
            .id("notice")
            .occlude()
            .relative()
            .w(px(340.))
            .h(px(64.))
            .flex()
            .items_center()
            .gap(px(12.))
            .pl(px(10.))
            .pr(px(16.))
            .cursor_pointer()
            .group("notice")
            .debug_selector(|| "notice".into())
            .role(gpui::Role::Button)
            .aria_label(label)
            .text_color(theme.onplate)
            .on_click(move |event, window, cx| on_press(event, window, cx))
            .on_hover(move |over, window, cx| on_hover(over, window, cx))
            .child(plate(Cut::bottom_right(9.), Some(theme.plate), None))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .opacity(0.)
                    .group_hover("notice", |hovered| hovered.opacity(1.))
                    .child(plate(
                        Cut::bottom_right(9.),
                        Some(theme.hover(theme.plate)),
                        None,
                    )),
            )
            .child(
                div()
                    .size(px(40.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme.accent)
                    .child(new_ring(22., theme.onaccent)),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .font_family(DISPLAY)
                            .text_size(px(17.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .line_height(px(18.7))
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .font_family(MONO)
                            .text_size(px(11.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.onplate.opacity(0.7))
                            .child(line),
                    ),
            )
            .child(
                svg()
                    .path(Icon::ArrowUp.path())
                    .ml_auto()
                    .size(px(18.))
                    .flex_none()
                    .text_color(theme.onplate),
            )
    }
}

/// The small line under the computer's name.
fn line(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::FoundNearby => "found nearby · on the shelf",
    }
}

/// What a screen reader says: the news, and where pressing it goes.
fn say(kind: NoticeKind, name: &str) -> String {
    match kind {
        NoticeKind::FoundNearby => format!("{name} found nearby. Show the shelf"),
    }
}
