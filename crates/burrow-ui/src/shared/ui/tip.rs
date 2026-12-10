//! The draft's `Tip` (`design/src/lib/components/Tip.svelte`): the name of a control, shown beside it.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, deferred, div, px, relative,
};

use crate::shared::motion;
use crate::shared::text::spaced_line;
use crate::shared::theme::{MONO, Theme};

/// The draft's `delay-150`: how long the pointer rests on the host before its name shows.
const TIP_WAIT: Duration = Duration::from_millis(150);

/// The draft's `transition-opacity`, whose default is 150ms.
const TIP_FADE: Duration = Duration::from_millis(150);

const TEXT_SIZE: f32 = 11.;

/// The draft's `tracking-[.06em]`.
const SPACING_EM: f32 = 0.06;

/// The gap between the host and its tip under it, as in the draft's `top-[calc(100%+6px)]`.
const GAP: f32 = 6.;

/// The gap between the host and its tip beside it, as in the draft's `left-[calc(100%+8px)]`.
const SIDE_GAP: f32 = 8.;

/// Where a tip floats beside its host, as the draft's `at`.
#[derive(Clone, Copy, Default)]
pub(crate) enum TipAt {
    /// Under the host, centred on it.
    #[default]
    Bottom,
    /// Right of the host, centred on its height.
    Right,
    /// Over the host, centred on it.
    Top,
}

/// The draft's `Tip`: the name of a control, floating beside it (6px under it, centred, unless told `at` another
/// place), so it never moves anything. The host is `relative()` and puts a `Tip` in only while its name shows: while
/// the pointer is on it, or the keyboard focus. It fades in after a short wait and goes at once.
#[derive(IntoElement)]
pub(crate) struct Tip {
    text: SharedString,
    at: TipAt,
}

impl Tip {
    pub(crate) fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            at: TipAt::default(),
        }
    }

    pub(crate) fn at(mut self, at: TipAt) -> Self {
        self.at = at;
        self
    }
}

impl RenderOnce for Tip {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let label = TipLabel::new(self.text).with_animation(
            "tip-fade",
            Animation::new(TIP_WAIT + TIP_FADE),
            |label, progress| label.opacity(fade_in(progress)),
        );
        // Deferred, so it is drawn over what comes after its host, such as the panel under the toolbar.
        deferred(match self.at {
            // The box spans the host and centres the label, which then overflows both sides alike when it is the
            // wider.
            TipAt::Bottom => div()
                .absolute()
                .top_full()
                .left_0()
                .right_0()
                .pt(px(GAP))
                .flex()
                .justify_center()
                .child(label),
            // The mirror of `Bottom`: the box's bottom edge is the host's top, so the label stands 6px over the host.
            TipAt::Top => div()
                .absolute()
                .bottom(relative(1.))
                .left_0()
                .right_0()
                .pb(px(GAP))
                .flex()
                .justify_center()
                .child(label),
            // The box spans the host's height and centres the label on it.
            TipAt::Right => div()
                .absolute()
                .left(relative(1.))
                .top_0()
                .bottom_0()
                .pl(px(SIDE_GAP))
                .flex()
                .items_center()
                .child(label),
        })
    }
}

/// How visible the label is when `progress` of the wait and the fade has passed: nothing while it waits (the draft's
/// `delay-150`), then along the curve of the draft's `transition-opacity`.
fn fade_in(progress: f32) -> f32 {
    let waited = TIP_WAIT.as_secs_f32() / (TIP_WAIT + TIP_FADE).as_secs_f32();
    if progress <= waited {
        return 0.;
    }
    motion::standard((progress - waited) / (1. - waited))
}

/// The box of a tip on its own, as the Library shows it beside the draft's.
#[derive(IntoElement)]
pub(crate) struct TipLabel {
    text: SharedString,
    opacity: f32,
}

impl TipLabel {
    pub(crate) fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            opacity: 1.,
        }
    }

    fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }
}

impl RenderOnce for TipLabel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .debug_selector(|| "tip".to_owned())
            .flex_none()
            .whitespace_nowrap()
            .px(px(8.))
            .py(px(4.))
            .border_1()
            .border_color(theme.plate)
            .bg(theme.plate)
            .font_family(MONO)
            .text_size(px(TEXT_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(TEXT_SIZE))
            .text_color(theme.onplate)
            .opacity(self.opacity)
            .child(spaced_line(self.text, SPACING_EM))
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext};

    use super::*;
    use crate::shared::motion;

    #[test]
    fn a_tip_waits_then_fades_in() {
        assert_eq!(fade_in(0.), 0.);
        assert_eq!(fade_in(0.49), 0.);
        assert_eq!(fade_in(0.75), motion::standard(0.5));
        assert_eq!(fade_in(1.), 1.);
    }

    /// A host at (100, 100), 61 by 19.5 as the draft's Latency fact is, or as wide as the test says.
    struct Probe {
        host_width: f32,
    }

    /// A host at (100, 100), 48 by 48 as the draft's tab is, with its tip at the right.
    struct RightProbe;

    /// A host at (100, 100), 28 by 28 as the draft's shelf button is, with its tip over it.
    struct TopProbe;

    impl Render for TopProbe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().absolute().left(px(100.)).top(px(100.)).child(
                div()
                    .id("host")
                    .debug_selector(|| "host".to_owned())
                    .relative()
                    .size(px(28.))
                    .child(Tip::new("Ignore").at(TipAt::Top)),
            )
        }
    }

    impl Render for RightProbe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().absolute().left(px(100.)).top(px(100.)).child(
                div()
                    .id("host")
                    .debug_selector(|| "host".to_owned())
                    .relative()
                    .size(px(48.))
                    .child(Tip::new("Desk").at(TipAt::Right)),
            )
        }
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().absolute().left(px(100.)).top(px(100.)).child(
                div()
                    .id("host")
                    .debug_selector(|| "host".to_owned())
                    .relative()
                    .w(px(self.host_width))
                    .h(px(19.5))
                    .child(Tip::new("Latency")),
            )
        }
    }

    fn drawn(cx: &mut TestAppContext, host_width: f32) -> (Bounds<Pixels>, Bounds<Pixels>) {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = cx.add_window_view(|_, _| Probe { host_width });
        window.run_until_parked();
        let mut window: VisualTestContext = window.clone();
        (
            window.debug_bounds("host").expect("the host is drawn"),
            window.debug_bounds("tip").expect("the tip is drawn"),
        )
    }

    #[gpui::test]
    fn a_tip_floats_six_pixels_under_its_host_centred(cx: &mut TestAppContext) {
        // 10px is narrower than any tip, so the tip overflows both sides; 120px is wider than the "Latency" tip on any text
        // system (69px on a Mac), so the tip has room to spare on both.
        for host_width in [10., 120.] {
            let (host, tip) = drawn(cx, host_width);

            assert!(tip.size.width > px(18.), "the tip has its name: {tip:?}");
            assert!(
                (f32::from(tip.top() - host.bottom()) - 6.).abs() <= 0.5,
                "6px under a {host_width}px host: {tip:?} under {host:?}"
            );
            assert!(
                (f32::from(tip.center().x - host.center().x)).abs() <= 0.5,
                "centred on a {host_width}px host: {tip:?} on {host:?}"
            );
        }
    }

    #[gpui::test]
    fn a_tip_at_the_right_floats_eight_pixels_beside_its_host_centred(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = cx.add_window_view(|_, _| RightProbe);
        window.run_until_parked();
        let mut window: VisualTestContext = window.clone();

        let host = window.debug_bounds("host").expect("the host is drawn");
        let tip = window.debug_bounds("tip").expect("the tip is drawn");

        assert!(
            (f32::from(tip.left() - host.right()) - 8.).abs() <= 0.5,
            "8px right of the host: {tip:?} beside {host:?}"
        );
        assert!(
            f32::from(tip.center().y - host.center().y).abs() <= 0.5,
            "centred on the host's height: {tip:?} beside {host:?}"
        );
    }

    #[gpui::test]
    fn a_tip_at_the_top_floats_six_pixels_over_its_host_centred(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = cx.add_window_view(|_, _| TopProbe);
        window.run_until_parked();
        let mut window: VisualTestContext = window.clone();

        let host = window.debug_bounds("host").expect("the host is drawn");
        let tip = window.debug_bounds("tip").expect("the tip is drawn");

        assert!(
            (f32::from(host.top() - tip.bottom()) - 6.).abs() <= 0.5,
            "6px over the host: {tip:?} over {host:?}"
        );
        assert!(
            f32::from(tip.center().x - host.center().x).abs() <= 0.5,
            "centred on the host: {tip:?} over {host:?}"
        );
    }
}
