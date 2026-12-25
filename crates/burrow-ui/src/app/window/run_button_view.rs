//! The run button of the toolbar: the draft's `Hold` button (`design/src/lib/components/Hold.svelte`) as `AppWindow` uses
//! it. It acts only once held down for `HOLD`, for what is hard to take back; letting go early only says to keep
//! holding. This View draws and reports input; what a hold is and when it ends is the Screen's (`app::root`).

use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::shared::callback::Callback;
use saseon::IconName;
use saseon::draw::{Cut, focus_ring, focus_visible};
use saseon::motion;
use saseon::prelude::FluentBuilder as _;
use saseon::theme::Theme;
use saseon::tooltip::Tooltip;
use saseon::{
    AnchoredPositionMode, Animation, AnimationExt as _, AnyElement, App, Div, FocusHandle,
    HoverListenerMode, InteractiveElement as _, IntoElement, Keystroke, MouseButton,
    ParentElement as _, Pixels, Point, RenderOnce, Role, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, anchored, deferred, div, point, px, svg,
};

use super::hold_cursor_view::HoldCursorView;
use super::toolbar_view::Running;

/// How long the button must be held: the draft's `HOLD_MS` (`hold.ts`), which its ring fills in too.
pub(crate) const HOLD: Duration = Duration::from_millis(800);

/// How long the screen says to keep holding after a hold ended early: the draft's `setTimeout(…, 1600)` of `hintHold`.
pub(crate) const HINT_FOR: Duration = Duration::from_millis(1600);

/// How long the ring takes to empty when a hold ends early: the draft's `duration-150` on the arc.
const LET_GO: Duration = Duration::from_millis(150);

/// The draft's `--animate-nudge`: 0.36s, twice.
const NUDGE: Duration = Duration::from_millis(720);
const NUDGES: f32 = 2.;
/// How far the icon swings each way, the draft's `translateX(±3px)`.
const NUDGE_REACH: f32 = 3.;

const SIZE: f32 = 48.;
const BORDER: f32 = 1.;
const ICON_SIZE: f32 = 22.;
/// The draft's `scale-90` on the power sign while it is held.
const HELD_ICON_SCALE: f32 = 0.9;

/// The ring's size, which puts its middle on the pointer.
const RING_SIZE: f32 = 48.;

/// What the button looks like now. The default is a button nobody is touching.
#[derive(Clone, Copy, Default)]
pub(crate) struct RunLook {
    /// The hold in progress, if any.
    pub(crate) held: Option<Held>,
    /// Where the pointer is on the button, in window coordinates, if it is: the ring stands there.
    pub(crate) pointer: Option<Point<Pixels>>,
    /// The number of the last hold that ended early, while the screen still says to keep holding.
    pub(crate) hint: Option<u64>,
    /// The ring emptying after a hold that ended early.
    pub(crate) letting_go: Option<LettingGo>,
}

/// A hold in progress: how it started and when.
#[derive(Clone, Copy)]
pub(crate) struct Held {
    pub(crate) from: HeldFrom,
    pub(crate) since: Instant,
}

/// What presses the button: the pointer, or Space or Enter on the focused button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HeldFrom {
    Pointer,
    Keyboard,
}

/// A hold that ended early: how much of the ring was full, and which hold it was, so a new one starts the motion over.
#[derive(Clone, Copy)]
pub(crate) struct LettingGo {
    pub(crate) filled: f32,
    pub(crate) number: u64,
}

#[expect(
    clippy::struct_field_names,
    reason = "every View's callbacks are named `on_…`, as the others' are"
)]
pub(crate) struct RunActions {
    /// The button was pressed, by the pointer or by a key.
    pub(crate) on_press: Callback<HeldFrom>,
    /// The press ended: the button or the key was let go, or the pointer left, or the focus went.
    pub(crate) on_let_go: Callback<()>,
    /// The pointer moved over the button (`Some`, in window coordinates) or left it (`None`).
    pub(crate) on_pointer: Callback<Option<Point<Pixels>>>,
}

impl RunActions {
    /// Actions that do nothing: for a story, or a test that only looks.
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn idle() -> Self {
        Self {
            on_press: Box::new(|_, _, _| {}),
            on_let_go: Box::new(|(): &(), _, _| {}),
            on_pointer: Box::new(|_, _, _| {}),
        }
    }
}

/// The draft's run buttons, one in the place of the other: the power sign in the accent while sharing, a bare ring
/// while stopped. Holding it flips it. It is a stop of the Tab key; Space and Enter hold it; the pointer or the
/// keyboard focus on it says what holding does under it.
#[derive(IntoElement)]
pub(crate) struct RunButtonView {
    running: Running,
    look: RunLook,
    /// The focus the screen watches, to let go when it leaves. A story gives none, and the button keeps its own.
    focus: Option<FocusHandle>,
    actions: RunActions,
}

impl RunButtonView {
    pub(crate) fn new(
        running: Running,
        look: RunLook,
        focus: Option<FocusHandle>,
        actions: RunActions,
    ) -> Self {
        Self {
            running,
            look,
            focus,
            actions,
        }
    }
}

impl RenderOnce for RunButtonView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let Self {
            running,
            look,
            focus,
            actions,
        } = self;
        let focus = match focus {
            Some(focus) => focus,
            None => window
                .use_keyed_state("toolbar-run-focus", cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone(),
        }
        .tab_stop(true);
        let ring = focus_visible(&focus, window);
        let hovered = window.use_keyed_state("toolbar-run-hover", cx, |_, _| false);
        let named = *hovered.read(cx) || ring;

        let now = cx.background_executor().now();
        let share = look
            .held
            .map(|held| held_share(now.saturating_duration_since(held.since)));
        if share.is_some() {
            // The arc fills with the time, which no event tells: ask for the next frame while it does.
            window.request_animation_frame();
        }
        let from_keyboard = matches!(
            look.held,
            Some(Held {
                from: HeldFrom::Keyboard,
                ..
            })
        );
        let keyboard_ring = from_keyboard.then(|| {
            deferred(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(cursor(share, look.letting_go)),
            )
        });
        let pointer_ring = look.pointer.filter(|_| !from_keyboard).map(|at| {
            let half = px(RING_SIZE / 2.);
            deferred(
                anchored()
                    .position_mode(AnchoredPositionMode::Window)
                    .snap_to_window()
                    .position(at - point(half, half))
                    .child(cursor(share, look.letting_go)),
            )
        });

        let (_, hint) = words(&running);
        let actions = Rc::new(actions);
        face(&running, &theme)
            .debug_selector(|| "toolbar-run".to_owned())
            .relative()
            .track_focus(&focus)
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover({
                let actions = Rc::clone(&actions);
                move |&on, window, cx| {
                    hovered.update(cx, |hovered, cx| {
                        *hovered = on;
                        cx.notify();
                    });
                    if !on {
                        (actions.on_pointer)(&None, window, cx);
                    }
                }
            })
            .on_mouse_move({
                let actions = Rc::clone(&actions);
                move |event, window, cx| (actions.on_pointer)(&Some(event.position), window, cx)
            })
            .on_mouse_down(MouseButton::Left, {
                let actions = Rc::clone(&actions);
                move |event, window, cx| {
                    // A press with no move before it still puts the ring under the pointer.
                    (actions.on_pointer)(&Some(event.position), window, cx);
                    (actions.on_press)(&HeldFrom::Pointer, window, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, {
                let actions = Rc::clone(&actions);
                move |_, window, cx| (actions.on_let_go)(&(), window, cx)
            })
            .on_key_down({
                let actions = Rc::clone(&actions);
                move |event, window, cx| {
                    if confirms(&event.keystroke) {
                        cx.stop_propagation();
                        // A key held down repeats; only its first press starts a hold.
                        if !event.is_held {
                            (actions.on_press)(&HeldFrom::Keyboard, window, cx);
                        }
                    }
                }
            })
            .on_key_up({
                let actions = Rc::clone(&actions);
                move |event, window, cx| {
                    if confirms(&event.keystroke) {
                        cx.stop_propagation();
                        (actions.on_let_go)(&(), window, cx);
                    }
                }
            })
            .child(icon(&running, look, &theme))
            .children(keyboard_ring)
            .children(pointer_ring)
            .when(ring, |button| {
                // The ring stands off the border box, and an absolute child is placed from inside the border.
                button.child(
                    div()
                        .absolute()
                        .top(px(-BORDER))
                        .left(px(-BORDER))
                        .right(px(-BORDER))
                        .bottom(px(-BORDER))
                        .child(focus_ring(Cut::default(), theme.ring())),
                )
            })
            .when(named, |button| button.child(Tooltip::new(hint)))
    }
}

/// What the button is called and what holding it does, as a screen reader hears them: the draft's `aria-label` and the
/// hint it reads out after it.
fn words(running: &Running) -> (&'static str, &'static str) {
    match running {
        Running::On { .. } => ("Stop", "Hold to stop"),
        Running::Off => ("Start", "Hold to start"),
    }
}

/// The button's box and its words: a filled accent square while sharing, a line square while stopped. The draft's
/// `cmd-primary` and `cmd-line` darken and grey under the pointer, as here.
fn face(running: &Running, theme: &Theme) -> Stateful<Div> {
    let (name, hint) = words(running);
    // One element for both, so the focus and the hover stay on it when it flips.
    let button = div()
        .id("toolbar-run-button")
        .role(Role::Button)
        .aria_label(name)
        .aria_description(hint)
        .size(px(SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .border_1();
    match running {
        Running::On { .. } => {
            let hover = theme.hover(theme.accent());
            button
                .border_color(theme.accent())
                .bg(theme.accent())
                .hover(move |style| style.border_color(hover).bg(hover))
        }
        Running::Off => button
            .border_color(theme.ink())
            .bg(theme.panel())
            .hover(move |style| style.bg(theme.panel2())),
    }
}

/// The power sign while sharing, a bare ring while stopped. While held the sign shrinks and the ring takes the accent;
/// after a hold that ended early the icon swings (the draft's `animate-nudge`, which reduced motion leaves still).
fn icon(running: &Running, look: RunLook, theme: &Theme) -> AnyElement {
    let held = look.held.is_some();
    let (glyph, color, size) = match running {
        Running::On { .. } => (
            IconName::Power,
            theme.onaccent(),
            if held {
                ICON_SIZE * HELD_ICON_SCALE
            } else {
                ICON_SIZE
            },
        ),
        Running::Off => (
            IconName::Off,
            if held { theme.accent() } else { theme.muted() },
            ICON_SIZE,
        ),
    };
    let icon = div()
        .debug_selector(|| "toolbar-run-icon".to_owned())
        .size(px(ICON_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(svg().path(glyph.path()).size(px(size)).text_color(color));
    match look.hint {
        Some(number) => icon
            .with_animation(
                ("run-nudge", number),
                Animation::new(NUDGE),
                |icon, progress| icon.relative().left(px(nudge_offset(progress))),
            )
            .into_any_element(),
        None => icon.into_any_element(),
    }
}

/// The ring: filling while held, emptying and fading when a hold ended early, empty otherwise.
fn cursor(share: Option<f32>, letting_go: Option<LettingGo>) -> AnyElement {
    if let Some(share) = share {
        return HoldCursorView::new(share).into_any_element();
    }
    match letting_go {
        Some(LettingGo { filled, number }) => HoldCursorView::new(filled)
            .with_animation(
                ("run-let-go", number),
                Animation::new(LET_GO).with_easing(motion::ease_out),
                move |_, progress| {
                    HoldCursorView::new(filled * (1. - progress)).arc_opacity(1. - progress)
                },
            )
            .into_any_element(),
        None => HoldCursorView::new(0.).into_any_element(),
    }
}

/// Whether the key holds the button: Space or Enter, as the draft's `confirmKey`.
fn confirms(keystroke: &Keystroke) -> bool {
    matches!(keystroke.key.as_str(), "space" | "enter")
}

/// How much of the hold time has gone, 0 to 1: what the ring's arc covers.
pub(crate) fn held_share(held_for: Duration) -> f32 {
    (held_for.as_secs_f32() / HOLD.as_secs_f32()).clamp(0., 1.)
}

/// How far the icon is from its place `progress` of the way through the nudge, in pixels (negative is left). Each swing
/// goes 0, then 3px left at a quarter, 3px right at three quarters, and back to 0, each stretch along `ease-in-out`,
/// as the draft's keyframes do; the nudge is two swings.
pub(crate) fn nudge_offset(progress: f32) -> f32 {
    if progress >= 1. {
        return 0.;
    }
    let swing = (progress * NUDGES).fract();
    let (from, to, starts, ends) = if swing < 0.25 {
        (0., -NUDGE_REACH, 0., 0.25)
    } else if swing < 0.75 {
        (-NUDGE_REACH, NUDGE_REACH, 0.25, 0.75)
    } else {
        (NUDGE_REACH, 0., 0.75, 1.)
    };
    from + (to - from) * motion::ease_in_out((swing - starts) / (ends - starts))
}

#[cfg(test)]
mod tests {
    use saseon::Element as _;

    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

    fn is_near(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() < 0.001
    }

    #[test]
    fn a_held_cursor_fills_with_the_time_held() {
        assert!(is_near(held_share(Duration::ZERO), 0.));
        assert!(is_near(held_share(Duration::from_millis(400)), 0.5));
        assert!(is_near(held_share(HOLD), 1.));
        assert!(is_near(held_share(Duration::from_secs(5)), 1.));
    }

    #[test]
    fn the_icon_swings_left_then_right_then_home_twice() {
        for (progress, offset) in [
            (0., 0.),
            (0.125, -3.),
            (0.375, 3.),
            (0.5, 0.),
            (0.625, -3.),
            (0.875, 3.),
            (1., 0.),
        ] {
            assert!(
                is_near(nudge_offset(progress), offset),
                "at {progress} the icon is {} from its place, not {offset}",
                nudge_offset(progress)
            );
        }
    }

    #[test]
    fn the_icon_is_between_its_marks_in_between() {
        let between = nudge_offset(0.0625);
        assert!(between < 0. && between > -3., "{between}");
    }

    #[test]
    fn space_and_enter_hold_the_button_and_other_keys_do_not() {
        for (key, holds) in [
            ("space", true),
            ("enter", true),
            ("a", false),
            ("tab", false),
        ] {
            let keystroke = Keystroke::parse(key).expect("a key GPUI knows");
            assert_eq!(confirms(&keystroke), holds, "{key}");
        }
    }

    #[test]
    fn the_run_button_is_an_enabled_button_named_for_what_holding_does() {
        for (running, name, hint) in [
            (Running::Off, "Start", "Hold to start"),
            (
                Running::On {
                    said: "Sharing with 1 of 2".into(),
                },
                "Stop",
                "Hold to stop",
            ),
        ] {
            let mut node = accesskit::Node::new(Role::Button);

            face(&running, &Theme::new(&Scheme::SASEON, ThemeMode::Light))
                .write_a11y_info(&mut node);

            assert!(!node.is_disabled(), "{name} is enabled");
            assert_eq!(node.label(), Some(name));
            assert_eq!(node.description(), Some(hint));
        }
    }
}
