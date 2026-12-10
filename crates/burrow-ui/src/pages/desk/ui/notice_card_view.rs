use std::time::Duration;

use burrow_domain::NoticeKind;
use gpui::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, ClickEvent, FocusHandle,
    InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, point, prelude::FluentBuilder, px, svg,
};

use crate::shared::assets::Icon;
use crate::shared::callback::Callback;
use crate::shared::draw::{
    Cut, NewRing, focus_ring, focus_visible, live_ring, offline_ring, plate,
};
use crate::shared::motion;
use crate::shared::text::micro;
use crate::shared::theme::{DISPLAY, Theme};

/// How long the notice takes to arrive and to leave, as in the web draft.
pub(crate) const NOTICE_FADE: Duration = Duration::from_millis(180);

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct NoticeCardState {
    /// The same news again has a new number, so the screen can tell it from the one it already showed.
    pub(crate) number: u64,
    pub(crate) name: SharedString,
    pub(crate) kind: NoticeKind,
}

/// Which way the notice is moving. Only the view needs to know: the screen decides when it turns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NoticeMotion {
    Arriving,
    Leaving,
}

/// How far to the right the notice stands when it is not there yet.
const SLIDE: f32 = 12.;

pub(crate) struct NoticeCardActions {
    pub(crate) on_press: Callback<ClickEvent>,
    /// Told whether the pointer is over the notice now.
    pub(crate) on_hover: Callback<bool>,
}

/// News from outside, said over the window's top right. It floats, so it moves nothing under it.
#[derive(IntoElement)]
pub(crate) struct NoticeCardView {
    state: NoticeCardState,
    motion: NoticeMotion,
    actions: NoticeCardActions,
    focus: Option<FocusHandle>,
}

/// The notice's corner is cut this much; its focus ring follows.
const CUT: f32 = 9.;

impl NoticeCardView {
    pub(crate) fn new(
        state: NoticeCardState,
        motion: NoticeMotion,
        actions: NoticeCardActions,
    ) -> Self {
        Self {
            state,
            motion,
            actions,
            focus: None,
        }
    }

    /// Lets the keyboard focus rest on the notice through `handle`. A notice that is leaving takes no focus.
    pub(crate) fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

impl RenderOnce for NoticeCardView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let NoticeCardState { name, kind, number } = self.state;
        let motion = self.motion;
        let live = motion == NoticeMotion::Arriving;
        let NoticeCardActions { on_press, on_hover } = self.actions;
        let label = SharedString::from(say(kind, &name));
        let focus = self.focus.filter(|_| live);
        div()
            .id("notice")
            .relative()
            .w(px(340.))
            .h(px(64.))
            .flex()
            .items_center()
            .gap(px(12.))
            .pl(px(10.))
            .pr(px(16.))
            // The box shadow is a rectangle, so it ignores the cut corner that the draft's shadow follows.
            .shadow(vec![BoxShadow {
                color: theme.shadow,
                offset: point(px(0.), px(10.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }])
            .debug_selector(|| "notice".into())
            .text_color(theme.onplate)
            // A leaving notice is inert, as in the draft: it cannot be pressed, hovered or hit.
            .when_some(focus, |card, handle| {
                card.track_focus(&handle)
                    .when(focus_visible(&handle, window), |card| {
                        card.child(focus_ring(Cut::bottom_right(CUT), theme.accent))
                    })
            })
            .when(live, |card| {
                card.occlude()
                    .cursor_pointer()
                    .group("notice")
                    .role(gpui::Role::Button)
                    .aria_label(label)
                    .on_click(move |event, window, cx| on_press(event, window, cx))
                    .on_hover(move |over, window, cx| on_hover(over, window, cx))
            })
            .child(plate(Cut::bottom_right(CUT), Some(theme.plate), None))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .opacity(0.)
                    .group_hover("notice", |hovered| hovered.opacity(1.))
                    .child(plate(
                        Cut::bottom_right(CUT),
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
                    .child(ring(kind, &theme)),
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
                            // The draft's `leading-tight`: 1.25 times the size.
                            .line_height(px(21.25))
                            .child(name),
                    )
                    .child(
                        micro(line(kind))
                            .truncate()
                            .text_color(theme.onplate.opacity(0.7)),
                    ),
            )
            .child(arrow(kind, &theme))
            .with_animation(
                match motion {
                    NoticeMotion::Arriving => ("notice-in", number),
                    NoticeMotion::Leaving => ("notice-out", number),
                },
                Animation::new(NOTICE_FADE).with_easing(motion::ease),
                move |card, progress| {
                    // Leaving runs the way arriving came, back along the same curve.
                    let here = match motion {
                        NoticeMotion::Arriving => progress,
                        NoticeMotion::Leaving => 1. - progress,
                    };
                    card.opacity(here).left(px(SLIDE * (1. - here)))
                },
            )
    }
}

/// The ring in the icon box: new, live or offline, as the draft's `Ring` draws each.
fn ring(kind: NoticeKind, theme: &Theme) -> AnyElement {
    match kind {
        NoticeKind::FoundNearby => NewRing::new(22., theme.onaccent).into_any_element(),
        NoticeKind::Connected => live_ring(22., theme.onaccent).into_any_element(),
        NoticeKind::Disconnected => offline_ring(22., theme.onaccent).into_any_element(),
    }
}

/// The arrow at the right edge points to the shelf, so only the news of a computer found nearby has one. The others
/// keep its place empty, as the draft does with `invisible`, so the words stand where they do.
fn arrow(kind: NoticeKind, theme: &Theme) -> AnyElement {
    match kind {
        NoticeKind::FoundNearby => svg()
            .path(Icon::ArrowUp.path())
            .ml_auto()
            .size(px(18.))
            .flex_none()
            .text_color(theme.onplate)
            .into_any_element(),
        NoticeKind::Connected | NoticeKind::Disconnected => {
            div().ml_auto().size(px(18.)).flex_none().into_any_element()
        }
    }
}

/// The small line under the computer's name.
fn line(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::FoundNearby => "found nearby · on the shelf",
        NoticeKind::Connected => "connected",
        NoticeKind::Disconnected => "disconnected",
    }
}

/// What a screen reader says: the news, and where pressing it goes.
fn say(kind: NoticeKind, name: &str) -> String {
    match kind {
        NoticeKind::FoundNearby => format!("{name} found nearby. Show the shelf"),
        NoticeKind::Connected => format!("{name} connected. Show it on the desk"),
        NoticeKind::Disconnected => format!("{name} disconnected. Show it on the desk"),
    }
}
