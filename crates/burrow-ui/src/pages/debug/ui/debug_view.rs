//! The debug window's view: how each computer answers, over the facts to check. The window's strip, with its name and
//! Close, is saseon's, which `saseon::open_window` puts above it.

use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::chart::LineChart;
use saseon::component::Size as ControlSize;
use saseon::description_list::{DescriptionItem, DescriptionList};
use saseon::draw::{Cut, live_ring, offline_ring};
use saseon::space::Space;
use saseon::styled::Side;
use saseon::text::{NO_VALUE, Step};
use saseon::theme::{Theme, Tone};
use saseon::title_bar::TITLE_BAR_HEIGHT;
use saseon::{
    ActiveTheme as _, App, Disableable as _, IconName, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, Sizable as _, Size,
    StatefulInteractiveElement as _, Styled as _, StyledExt as _, ThemeStyled as _, Window,
    WindowBorder, div, px, size,
};

/// How a computer on the desk answers, as the debug window shows it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum ComputerLink {
    /// Connected: a ring with a dot, the latest round trip written for people, and the recent round trips in
    /// milliseconds, oldest first.
    Live {
        latency: SharedString,
        samples: Vec<f32>,
    },
    /// Connected, before a round trip has been measured: a ring with a dot, the name and the round trip muted, no graph.
    Measuring,
    /// Not connected: a dashed ring, the name muted, no round trip.
    Offline,
}

/// One computer's line in the debug window.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct DebugComputer {
    pub(crate) name: SharedString,
    pub(crate) link: ComputerLink,
}

/// The facts under the computers, each already written for people. `None` is one the core has not given.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct DebugFacts {
    /// The TLS version and key exchange the connections use.
    pub(crate) tls: Option<SharedString>,
    /// The port this computer listens on, and whether it was chosen for it.
    pub(crate) port: Option<SharedString>,
    /// The service name this computer announces itself under on the network.
    pub(crate) mdns_service: Option<SharedString>,
    /// The layout rev every computer agreed on at the handshake.
    pub(crate) layout_rev: Option<SharedString>,
    /// The computer in control.
    pub(crate) in_control: Option<SharedString>,
    /// The last clipboard that crossed between computers, and how big it was.
    pub(crate) last_clipboard: Option<SharedString>,
    /// This computer's fingerprint, to read out when a computer is first trusted.
    pub(crate) fingerprint: Option<SharedString>,
}

/// What the debug window shows. The default is what the app shows before the core gives it anything: no computers
/// and every fact unknown.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct DebugState {
    pub(crate) computers: Vec<DebugComputer>,
    pub(crate) facts: DebugFacts,
}

pub(crate) const WIDTH: f32 = 340.;
/// The window's top right corner is cut this much, since it is small.
const CUT: f32 = 14.;
/// The window's edge, which takes this much of the window on every side, and the rule over the facts.
const LINE: f32 = 1.;
const RING_SIZE: f32 = 16.;
/// A computer's line is as tall as its graph.
const COMPUTER_HEIGHT: f32 = 20.;
const GRAPH_WIDTH: f32 = 96.;
/// A round trip this long, in milliseconds, reaches the top of the graph; a longer one stays there.
const GRAPH_CEILING_MS: f32 = 10.;
/// How many round trips the graph holds.
const GRAPH_SPAN: usize = 40;
/// Room for a round trip of three digits, so the graphs stand under each other.
const LATENCY_WIDTH: f32 = 48.;
/// The names of the facts are at most four letters.
const TERM_WIDTH: f32 = 48.;
/// Six facts of a line each, and the fingerprint, whose line holds a button.
const FACT_COUNT: usize = 6;
const FACT_HEIGHT: f32 = Step::Body.line_height();
const COPY_SIZE: f32 = saseon::button::height(ControlSize::XSmall);

/// The size of a window that shows exactly `state`: the width is fixed and the height follows the computers. The facts
/// do not change its height, since each has its line whether it is known or not.
pub(crate) fn debug_window_size(state: &DebugState) -> Size<Pixels> {
    let pad = 2. * Space::Gap.px();
    let gap = Space::Near.px();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a handful of computers and facts"
    )]
    let (lines, facts) = (state.computers.len() as f32, FACT_COUNT as f32);
    // Each line is a cell, and the gaps are between them.
    let computers = pad + lines * COMPUTER_HEIGHT + (lines - 1.).max(0.) * gap;
    let facts = LINE + pad + facts * FACT_HEIGHT + COPY_SIZE + facts * FACT_GAP;
    size(
        px(WIDTH),
        px(LINE) + TITLE_BAR_HEIGHT + px(computers + facts + LINE),
    )
}

/// How far saseon's small description list sets its lines apart.
const FACT_GAP: f32 = 4.;

/// The debug window's edge, which saseon's root draws round the view: cut at the top right and with no marks.
pub(crate) fn debug_border(border: WindowBorder) -> WindowBorder {
    border.cut(Cut::top_right(CUT)).marks(false)
}

#[derive(IntoElement)]
pub(crate) struct DebugView {
    state: DebugState,
}

impl DebugView {
    pub(crate) fn new(state: DebugState) -> Self {
        Self { state }
    }
}

impl RenderOnce for DebugView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let DebugState { computers, facts } = self.state;
        div()
            .debug_selector(|| "debug".into())
            .w_full()
            .v_flex()
            .child(
                div()
                    .id("debug-computers")
                    .role(Role::List)
                    .aria_label("Computers")
                    .v_flex()
                    .gap_by(Space::Near)
                    .pad(Space::Gap)
                    .children(
                        computers
                            .into_iter()
                            .enumerate()
                            .map(|(index, computer)| computer_row(index, computer, &theme)),
                    ),
            )
            .child(
                div()
                    .pad(Space::Gap)
                    .rule(Side::Top, Tone::Hair, &theme)
                    .child(facts_list(facts)),
            )
    }
}

fn computer_row(index: usize, computer: DebugComputer, theme: &Theme) -> impl IntoElement {
    let DebugComputer { name, link } = computer;
    let ink = theme.tone(Tone::Ink);
    let (ring, samples, latency, tone) = match link {
        ComputerLink::Live { latency, samples } => (
            live_ring(RING_SIZE, ink).into_any_element(),
            samples,
            latency,
            Tone::Ink,
        ),
        ComputerLink::Measuring => (
            live_ring(RING_SIZE, ink).into_any_element(),
            Vec::new(),
            NO_VALUE.into(),
            Tone::Muted,
        ),
        ComputerLink::Offline => (
            offline_ring(RING_SIZE, ink).into_any_element(),
            Vec::new(),
            NO_VALUE.into(),
            Tone::Muted,
        ),
    };
    div()
        .id(("debug-computer", index))
        .debug_selector(|| "debug-computer".into())
        .role(Role::ListItem)
        .aria_label(format!("{name} {latency}"))
        .flex()
        .items_center()
        .h(px(COMPUTER_HEIGHT))
        .gap_by(Space::Near)
        .tone(tone, theme)
        .child(ring)
        .child(
            div()
                .debug_selector(|| "debug-name".into())
                .flex_1()
                .min_w_0()
                .truncate()
                .step(Step::Strong)
                .child(name),
        )
        .child(
            div()
                .debug_selector(|| "debug-graph".into())
                .flex_none()
                .w(px(GRAPH_WIDTH))
                .h(px(COMPUTER_HEIGHT))
                .children((samples.len() > 1).then(|| graph(index, &samples, theme))),
        )
        .child(
            div()
                .debug_selector(|| "debug-latency".into())
                .flex_none()
                .w(px(LATENCY_WIDTH))
                .text_right()
                .step(Step::Mono)
                .child(latency),
        )
}

/// The latest round trips as a line, oldest at the left. A short history ends short of the right edge.
fn graph(index: usize, samples: &[f32], theme: &Theme) -> impl IntoElement {
    let points = graph_points(samples);
    LineChart::new(points)
        .id(("debug-graph", index))
        .x(|(at, _): &(usize, f64)| SharedString::from(at.to_string()))
        .y(|(_, milliseconds): &(usize, f64)| *milliseconds)
        .y_domain(0., f64::from(GRAPH_CEILING_MS))
        .y_padding(0., 0.)
        .point_count(GRAPH_SPAN)
        .linear()
        .stroke(theme.tone(Tone::Accent))
        .x_axis(false)
        .grid(false)
        .interactive(false)
        .appear(false)
}

/// The last `GRAPH_SPAN` round trips by their place, one past the ceiling at the ceiling.
fn graph_points(samples: &[f32]) -> Vec<(usize, f64)> {
    samples[samples.len().saturating_sub(GRAPH_SPAN)..]
        .iter()
        .map(|milliseconds| f64::from(milliseconds.min(GRAPH_CEILING_MS)))
        .enumerate()
        .collect()
}

fn facts_list(facts: DebugFacts) -> impl IntoElement {
    let rows: [_; FACT_COUNT] = [
        ("tls", facts.tls),
        ("port", facts.port),
        ("mdns", facts.mdns_service),
        ("rev", facts.layout_rev),
        ("ctl", facts.in_control),
        ("clip", facts.last_clipboard),
    ];
    DescriptionList::new()
        .label_width(px(TERM_WIDTH))
        .with_size(ControlSize::Small)
        .children(rows.map(|(name, value)| {
            DescriptionItem::new(name).value(one_line(name, known(value)).into_any_element())
        }))
        .child(DescriptionItem::new("fp").value(fingerprint(known(facts.fingerprint))))
}

fn known(value: Option<SharedString>) -> SharedString {
    value.unwrap_or_else(|| NO_VALUE.into())
}

/// A value cut where its line ends, and read whole.
fn one_line(name: &'static str, value: SharedString) -> impl IntoElement {
    static_text(
        SharedString::from(format!("debug-fact-{name}")),
        value.clone(),
        div()
            .debug_selector(move || format!("debug-fact-{name}"))
            .min_w_0()
            .truncate()
            .step(Step::Body)
            .child(value),
    )
}

/// The fingerprint is the one fact with a button: it can be copied, to compare it on another computer. Copy is drawn
/// only, since the clipboard is reached in a later step.
fn fingerprint(value: SharedString) -> saseon::AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_by(Space::Near)
        .child(div().flex_1().min_w_0().child(one_line("fp", value)))
        .child(
            Button::icon_only("debug-copy", IconName::Copy, "Copy fingerprint")
                .ghost()
                .with_size(ControlSize::XSmall)
                .disabled(true),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use saseon::test::{a11y_tree, open};
    use saseon::theme::{Scheme, ThemeMode};
    use saseon::title_bar::WindowKey;
    use saseon::{Context, Render, TestAppContext, TitleBar, VisualTestContext};

    use super::*;

    /// The view as the window stands: under saseon's strip and in the edge its root draws.
    struct Page(DebugState);

    impl Render for Page {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            // The page fills the window, so the window's box inside it takes the height of what it holds.
            div().child(
                div().w(px(WIDTH)).child(
                    debug_border(WindowBorder::new().maximized(false))
                        .child(TitleBar::new().keys([WindowKey::Close]).child("Debug"))
                        .child(DebugView::new(self.0.clone())),
                ),
            )
        }
    }

    const PING: [f32; 12] = [2., 2., 3., 2., 4., 2., 3., 2., 2., 6., 3., 2.];

    fn computer(name: &'static str, link: ComputerLink) -> DebugComputer {
        DebugComputer {
            name: name.into(),
            link,
        }
    }

    fn measured() -> ComputerLink {
        ComputerLink::Live {
            latency: "2 ms".into(),
            samples: PING.to_vec(),
        }
    }

    fn the_window(cx: &mut TestAppContext, state: DebugState) -> VisualTestContext {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (_, window) = open(cx, |_, _| Page(state));
        window.simulate_resize(size(px(600.), px(600.)));
        window.run_until_parked();
        window
    }

    #[saseon::test]
    fn each_computer_is_read_with_its_round_trip(cx: &mut TestAppContext) {
        let state = DebugState {
            computers: vec![
                computer("desk-pc", measured()),
                computer("air-13", ComputerLink::Measuring),
                computer("thinkpad", ComputerLink::Offline),
            ],
            facts: DebugFacts::default(),
        };
        let mut window = the_window(cx, state);

        let tree = a11y_tree(&mut window);

        for row in [
            "ListItem \"desk-pc 2 ms\"",
            "ListItem \"air-13 \u{2014}\"",
            "ListItem \"thinkpad \u{2014}\"",
        ] {
            assert!(tree.contains(row), "{row} in\n{tree}");
        }
    }

    #[saseon::test]
    fn a_fact_is_read_whole_and_one_not_known_is_a_dash(cx: &mut TestAppContext) {
        let state = DebugState {
            computers: Vec::new(),
            facts: DebugFacts {
                port: Some("24801 auto".into()),
                fingerprint: Some("3F:A1:0C:77:5D:92:E4:18".into()),
                ..DebugFacts::default()
            },
        };
        let mut window = the_window(cx, state);

        let tree = a11y_tree(&mut window);

        assert!(tree.contains("value=\"24801 auto\""), "{tree}");
        assert!(tree.contains("value=\"3F:A1:0C:77:5D:92:E4:18\""), "{tree}");
        assert_eq!(tree.matches("value=\"\u{2014}\"").count(), 5, "{tree}");
    }

    #[saseon::test]
    fn the_window_is_as_large_as_what_it_draws(cx: &mut TestAppContext) {
        for state in [
            DebugState::default(),
            DebugState {
                computers: vec![computer("desk-pc", measured())],
                facts: DebugFacts::default(),
            },
            DebugState {
                computers: vec![
                    computer("desk-pc", measured()),
                    computer("thinkpad", ComputerLink::Offline),
                ],
                facts: DebugFacts::default(),
            },
        ] {
            let wanted = debug_window_size(&state);

            let mut window = the_window(cx, state);
            let drawn = window
                .debug_bounds("window-frame")
                .expect("the window is drawn")
                .size;

            assert!(
                (f32::from(drawn.width) - f32::from(wanted.width)).abs() <= 0.5
                    && (f32::from(drawn.height) - f32::from(wanted.height)).abs() <= 0.5,
                "the window draws {drawn:?}, its size says {wanted:?}"
            );
        }
    }

    #[test]
    fn the_graph_keeps_the_last_forty_and_stops_at_its_ceiling() {
        let samples: Vec<f32> = (0..45u8).map(f32::from).collect();

        let points = graph_points(&samples);

        assert_eq!(points.len(), 40);
        assert_eq!(points[0], (0, 5.), "the first five are gone");
        assert_eq!(points[39], (39, 10.), "past the ceiling it stays there");
    }
}
