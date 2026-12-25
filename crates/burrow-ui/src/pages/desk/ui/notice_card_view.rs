use std::time::Duration;

use crate::shared::callback::Callback;
use burrow_domain::NoticeKind;
use saseon::IconName;
use saseon::draw::{Cut, NewRing, focus_ring, focus_visible, live_ring, offline_ring, plate};
use saseon::label::Label;
use saseon::motion;
use saseon::theme::{DISPLAY, Theme};
use saseon::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, ClickEvent, FocusHandle,
    InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, point, prelude::FluentBuilder, px, svg,
};

/// How long the notice takes to arrive and to leave, as in the web draft.
pub(crate) const NOTICE_FADE: Duration = Duration::from_millis(180);

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct NoticeCardState {
    /// The same news again has a new number, so the screen can tell it from the one it already showed.
    pub(crate) number: u64,
    /// The computer's name, or how many there are.
    pub(crate) who: SharedString,
    /// Whether it is about more than one.
    pub(crate) several: bool,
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
        let NoticeCardState {
            who,
            several,
            kind,
            number,
        } = self.state;
        let motion = self.motion;
        let live = motion == NoticeMotion::Arriving;
        let NoticeCardActions { on_press, on_hover } = self.actions;
        let label = SharedString::from(go(kind, &who, several));
        let announcement = say(kind, &who, several);
        let focus = self.focus.filter(|_| live);
        let card = div()
            .id("notice")
            .relative()
            .w(px(340.))
            .h(px(64.))
            .flex()
            .items_center()
            .gap(px(12.))
            // The draft's 1px plate border sits outside its 10px and 16px padding.
            .pl(px(11.))
            .pr(px(17.))
            // The box shadow is a rectangle, so it ignores the cut corner that the draft's shadow follows.
            .shadow(vec![BoxShadow {
                color: theme.shadow(),
                offset: point(px(0.), px(10.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }])
            .debug_selector(|| "notice".into())
            .text_color(theme.onplate())
            // A leaving notice is inert, as in the draft: it cannot be pressed, hovered or hit.
            .when_some(focus, |card, handle| {
                card.track_focus(&handle)
                    .when(focus_visible(&handle, window), |card| {
                        card.child(focus_ring(Cut::bottom_right(CUT), theme.ring()))
                    })
            })
            .when(live, |card| {
                card.occlude()
                    .cursor_pointer()
                    .group("notice")
                    .role(saseon::Role::Button)
                    .aria_label(label)
                    .on_click(move |event, window, cx| on_press(event, window, cx))
                    .on_hover(move |over, window, cx| on_hover(over, window, cx))
            })
            .child(plate(Cut::bottom_right(CUT), Some(theme.plate()), None))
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
                        Some(theme.hover(theme.plate())),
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
                    .bg(theme.accent())
                    .child(symbol(kind, &theme)),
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
                            .font_weight(saseon::FontWeight::SEMIBOLD)
                            // The draft's `leading-tight`: 1.25 times the size.
                            .line_height(px(21.25))
                            .child(who),
                    )
                    .child(
                        Label::micro(line(kind))
                            .truncate()
                            .text_color(theme.onplate().opacity(0.7)),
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
            );

        div()
            .id("notice-group")
            .role(saseon::Role::Group)
            .when(live, |group| {
                group.a11y_synthetic_children(move |tree| {
                    // The draft's polite status is a sibling of the button and occupies no space.
                    let mut status = accesskit::Node::new(saseon::Role::Status);
                    status.set_live(accesskit::Live::Polite);
                    status.set_label(announcement.as_str());
                    status.set_value(announcement);
                    tree.push_child(tree.synthetic_node_id(number), status);
                })
            })
            .child(card)
    }
}

/// The draft draws a 22px icon in place of the live ring when the notice has its own symbol.
fn symbol(kind: NoticeKind, theme: &Theme) -> AnyElement {
    match kind {
        NoticeKind::FoundNearby => NewRing::new(22., theme.onaccent()).into_any_element(),
        NoticeKind::Connected => live_ring(22., theme.onaccent()).into_any_element(),
        NoticeKind::ClipboardTooBig => svg()
            .path(IconName::Clipboard.path())
            .size(px(22.))
            .text_color(theme.onaccent())
            .into_any_element(),
        NoticeKind::Disconnected | NoticeKind::PairingEnded => {
            offline_ring(22., theme.onaccent()).into_any_element()
        }
        NoticeKind::PairingAsked => svg()
            .path(IconName::Link.path())
            .size(px(22.))
            .text_color(theme.onaccent())
            .into_any_element(),
    }
}

/// The arrow at the right edge points to the shelf, so only the news of a computer that waits there has one: found
/// nearby, or off the desk since it ended the pairing. The others keep its place empty, as the draft does with
/// `invisible`, so the words stand where they do.
fn arrow(kind: NoticeKind, theme: &Theme) -> AnyElement {
    match kind {
        NoticeKind::FoundNearby | NoticeKind::PairingEnded => svg()
            .path(IconName::ArrowUp.path())
            .ml_auto()
            .size(px(18.))
            .flex_none()
            .text_color(theme.onplate())
            .into_any_element(),
        NoticeKind::Connected
        | NoticeKind::Disconnected
        | NoticeKind::ClipboardTooBig
        | NoticeKind::PairingAsked => div().ml_auto().size(px(18.)).flex_none().into_any_element(),
    }
}

/// The small line under the computer's name, in the capitals the draft draws it in.
fn line(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::FoundNearby => "FOUND NEARBY · ON THE SHELF",
        NoticeKind::Connected => "CONNECTED",
        NoticeKind::Disconnected => "DISCONNECTED",
        NoticeKind::ClipboardTooBig => "CLIPBOARD TOO BIG TO SHARE",
        NoticeKind::PairingAsked => "ASKS TO PAIR",
        NoticeKind::PairingEnded => "ENDED THE PAIRING · ON THE SHELF",
    }
}

/// The accessible name of the button includes where pressing it goes.
fn go(kind: NoticeKind, who: &str, several: bool) -> String {
    let them = if several { "them" } else { "it" };
    match kind {
        NoticeKind::ClipboardTooBig => {
            format!("{who} copied something too big to share. Show it on the desk")
        }
        NoticeKind::FoundNearby => format!("{who} found nearby. Show the shelf"),
        NoticeKind::Connected => format!("{who} connected. Show {them} on the desk"),
        NoticeKind::Disconnected => format!("{who} disconnected. Show {them} on the desk"),
        NoticeKind::PairingAsked => format!("{who} asks to pair. Show the desk"),
        NoticeKind::PairingEnded => format!("{who} ended the pairing. Show the shelf"),
    }
}

/// The status announces the news independently of the button's accessible name.
fn say(kind: NoticeKind, who: &str, several: bool) -> String {
    match kind {
        NoticeKind::FoundNearby if several => {
            format!("{who} found nearby. They wait on the shelf below the board.")
        }
        NoticeKind::FoundNearby => {
            format!("{who} found nearby. It waits on the shelf below the board.")
        }
        NoticeKind::Connected => format!("{who} connected."),
        NoticeKind::Disconnected => format!("{who} disconnected."),
        NoticeKind::ClipboardTooBig => format!(
            "{who} copied something too big to share. Pasting here gives the last thing that came over."
        ),
        NoticeKind::PairingAsked => format!("{who} asks to pair."),
        NoticeKind::PairingEnded => format!(
            "{who} ended the pairing, so it is off the desk here too. It waits on the shelf below the board."
        ),
    }
}
