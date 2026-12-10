//! The debug window's view.

use gpui::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px, svg,
};

use super::sparkline::sparkline;
use crate::shared::a11y::disabled;
use crate::shared::assets::Icon;
use crate::shared::draw::{Cut, live_ring, offline_ring, plate};
use crate::shared::text::{NO_VALUE, micro};
use crate::shared::theme::{MONO, SANS, Theme};

/// How a computer on the desk answers, as the debug window shows it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum ComputerLink {
    /// Connected: a ring with a dot, the latest round trip written for people, and the recent round trips in
    /// milliseconds, oldest first.
    Live {
        latency: SharedString,
        samples: Vec<f32>,
    },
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

const WIDTH: f32 = 320.;
const HEAD_HEIGHT: f32 = 36.;
const HEAD_ICON: f32 = 16.;
const BUTTON_SIZE: f32 = 28.;
const COPY_SIZE: f32 = 24.;
const COPY_ICON: f32 = 14.;
/// The padding of the computers and of the facts.
const PADDING: f32 = 12.;
const RING_SIZE: f32 = 16.;
/// The ring's cell, the name, the graph and the round trip: the gap the draft puts between them.
const COLUMN_GAP: f32 = 10.;
const RING_CELL: f32 = 20.;
/// The round trip's cell: the draft's `5ch`, which it counts in the list's own font, 46.25px.
const LATENCY_CELL: f32 = 46.25;
const NAME_SIZE: f32 = 13.;
const FACT_SIZE: f32 = 12.;
/// The width of a fact's name: the draft's column is as wide as its longest, four letters of 7.2px.
const FACT_TERM_WIDTH: f32 = 28.8;

/// The draft's debug window: a head over the computers and their round trips, over the facts. Close and Copy are drawn
/// only: the window opens and the clipboard is reached in later steps.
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
        let theme = *cx.global::<Theme>();
        div()
            .id("debug")
            .role(Role::Dialog)
            .aria_label("Debug")
            .debug_selector(|| "debug".into())
            .relative()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .text_color(theme.ink)
            // The plate draws its line without taking room, so the box keeps 1px for it.
            .p(px(1.))
            .child(plate(
                Cut::top_right(14.),
                Some(theme.panel),
                Some(theme.ink),
            ))
            .child(head(theme))
            .child(computers(&self.state.computers, theme))
            .child(facts(&self.state.facts, theme))
    }
}

fn head(theme: Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(HEAD_HEIGHT))
        .pl(px(PADDING))
        .pr(px(4.))
        .border_b_1()
        .border_color(theme.hair)
        .child(
            svg()
                .path(Icon::Pulse.path())
                .size(px(HEAD_ICON))
                .flex_none()
                .text_color(theme.ink),
        )
        .child(micro("Debug").text_color(theme.ink))
        .child(close_button(theme))
}

fn close_button(theme: Theme) -> impl IntoElement {
    disabled(
        div()
            .id("close-debug")
            .debug_selector(|| "debug-close".into())
            .role(Role::Button)
            .aria_label("Close debug window")
            .ml_auto()
            .flex_none()
            .size(px(BUTTON_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(Icon::Close.path())
                    .size(px(HEAD_ICON))
                    .flex_none()
                    .text_color(theme.muted),
            ),
    )
}

fn computers(computers: &[DebugComputer], theme: Theme) -> impl IntoElement {
    div()
        .id("debug-computers")
        .role(Role::List)
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(PADDING))
        .children(
            computers
                .iter()
                .enumerate()
                .map(|(index, computer)| computer_row(index, computer, theme)),
        )
}

fn computer_row(index: usize, computer: &DebugComputer, theme: Theme) -> impl IntoElement {
    let (ring, samples, latency, color) = match &computer.link {
        ComputerLink::Live { latency, samples } => (
            live_ring(RING_SIZE, theme.ink).into_any_element(),
            samples.clone(),
            latency.clone(),
            theme.ink,
        ),
        ComputerLink::Offline => (
            offline_ring(RING_SIZE, theme.ink).into_any_element(),
            Vec::new(),
            SharedString::from(NO_VALUE),
            theme.muted,
        ),
    };
    div()
        .id(("debug-computer", index))
        .debug_selector(|| "debug-computer".into())
        .role(Role::ListItem)
        .aria_label(format!("{} {latency}", computer.name))
        .flex()
        .items_center()
        .gap(px(COLUMN_GAP))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .w(px(RING_CELL))
                .child(ring),
        )
        .child(
            div()
                .debug_selector(|| "debug-name".into())
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .font_family(SANS)
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(NAME_SIZE))
                .line_height(px(NAME_SIZE * 1.5))
                .text_color(color)
                .child(computer.name.clone()),
        )
        .child(sparkline(samples, theme.accent, theme.faint))
        .child(
            div()
                .debug_selector(|| "debug-latency".into())
                .flex_none()
                .w(px(LATENCY_CELL))
                .text_right()
                .font_family(MONO)
                .font_weight(FontWeight::NORMAL)
                .text_size(px(FACT_SIZE))
                .line_height(px(FACT_SIZE * 1.5))
                .text_color(color)
                .child(latency),
        )
}

fn facts(facts: &DebugFacts, theme: Theme) -> impl IntoElement {
    let rows = [
        ("tls", facts.tls.as_ref()),
        ("port", facts.port.as_ref()),
        ("mdns", facts.mdns_service.as_ref()),
        ("rev", facts.layout_rev.as_ref()),
        ("ctl", facts.in_control.as_ref()),
        ("clip", facts.last_clipboard.as_ref()),
    ];
    div()
        .id("debug-facts")
        .role(Role::DescriptionList)
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(PADDING))
        .border_t_1()
        .border_color(theme.hair)
        .font_family(MONO)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(FACT_SIZE))
        .line_height(px(FACT_SIZE * 1.5))
        .children(
            rows.iter()
                .enumerate()
                .map(|(index, &(name, value))| fact_row(index, name, value, theme)),
        )
        .child(fingerprint_row(
            rows.len(),
            facts.fingerprint.as_ref(),
            theme,
        ))
}

fn known(value: Option<&SharedString>) -> SharedString {
    value.cloned().unwrap_or_else(|| NO_VALUE.into())
}

fn fact_term(index: usize, name: &'static str, theme: Theme) -> impl IntoElement {
    div()
        .id(("fact-term", index))
        .role(Role::Term)
        .aria_label(name)
        .flex_none()
        .w(px(FACT_TERM_WIDTH))
        .text_color(theme.muted)
        .child(name)
}

fn fact_row(
    index: usize,
    name: &'static str,
    value: Option<&SharedString>,
    theme: Theme,
) -> impl IntoElement {
    let value = known(value);
    div()
        .debug_selector(move || format!("debug-fact-row-{name}"))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .child(fact_term(index, name, theme))
        .child(
            div()
                .id(("fact-value", index))
                .debug_selector(move || format!("debug-fact-{name}"))
                .role(Role::Definition)
                .aria_label(value.clone())
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .text_color(theme.ink)
                .child(value),
        )
}

/// The fingerprint is the one fact with a button: it can be copied, to compare it on another computer.
fn fingerprint_row(index: usize, value: Option<&SharedString>, theme: Theme) -> impl IntoElement {
    let value = known(value);
    div()
        .debug_selector(|| "debug-fact-row-fp".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .child(fact_term(index, "fp", theme))
        .child(
            div()
                .id(("fact-value", index))
                .debug_selector(|| "debug-fact-fp".into())
                .role(Role::Definition)
                .aria_label(value.clone())
                .flex_1()
                .min_w(px(0.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_color(theme.ink)
                .child(div().min_w(px(0.)).truncate().child(value))
                .child(copy_button(theme)),
        )
}

fn copy_button(theme: Theme) -> impl IntoElement {
    disabled(
        div()
            .id("copy-fingerprint")
            .debug_selector(|| "debug-copy".into())
            .role(Role::Button)
            .aria_label("Copy fingerprint")
            .ml_auto()
            .flex_none()
            .size(px(COPY_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(Icon::Copy.path())
                    .size(px(COPY_ICON))
                    .flex_none()
                    .text_color(theme.muted),
            ),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Element as _, Pixels, Render, TestAppContext, VisualTestContext};
    use serde_json::Value;

    use super::*;

    struct Page(DebugState);

    impl Render for Page {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().child(DebugView::new(self.0.clone()))
        }
    }

    const PING: [f32; 12] = [2., 2., 3., 2., 4., 2., 3., 2., 2., 6., 3., 2.];

    fn desk_pc() -> DebugComputer {
        DebugComputer {
            name: "desk-pc".into(),
            link: ComputerLink::Live {
                latency: "2 ms".into(),
                samples: (0..40).map(|index| PING[index % 12]).collect(),
            },
        }
    }

    fn thinkpad() -> DebugComputer {
        DebugComputer {
            name: "thinkpad".into(),
            link: ComputerLink::Offline,
        }
    }

    fn fact(text: &'static str) -> SharedString {
        text.into()
    }

    /// The draft's two computers and its facts.
    fn draft_state() -> DebugState {
        DebugState {
            computers: vec![desk_pc(), thinkpad()],
            facts: DebugFacts {
                tls: Some(fact("1.3 \u{b7} X25519MLKEM768")),
                port: Some(fact("24801 auto")),
                mdns_service: Some(fact("_burrow._tcp")),
                layout_rev: Some(fact("14 \u{b7} same on all")),
                in_control: Some(fact("studio-mac")),
                last_clipboard: Some(fact("studio-mac \u{b7} 12 KB")),
                fingerprint: Some(fact("3F:A1:0C:77:5D:92:E4:18")),
            },
        }
    }

    fn the_window(cx: &mut TestAppContext, state: DebugState) -> VisualTestContext {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_page, window) = cx.add_window_view(|_, _| Page(state));
        let window: VisualTestContext = window.clone();
        window.run_until_parked();
        window
    }

    /// Whether a part stands at (x, y) from the window's top left, with this size, to half a pixel: the draft's numbers
    /// have fractions that GPUI lays out in device pixels.
    fn assert_part(
        window: &mut VisualTestContext,
        selector: &'static str,
        (x, y, width, height): (f32, f32, f32, f32),
    ) {
        let origin = window
            .debug_bounds("debug")
            .expect("the window is drawn")
            .origin;
        let part = window
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is drawn"));
        let actual = [
            part.origin.x - origin.x,
            part.origin.y - origin.y,
            part.size.width,
            part.size.height,
        ]
        .map(f32::from);
        for (name, (expected, actual)) in ["x", "y", "width", "height"]
            .into_iter()
            .zip([x, y, width, height].into_iter().zip(actual))
        {
            assert!(
                (expected - actual).abs() <= 0.5,
                "{selector}'s {name} is {actual}, the draft has {expected}: {part:?}"
            );
        }
    }

    fn size_of(window: &mut VisualTestContext) -> Bounds<Pixels> {
        window.debug_bounds("debug").expect("the window is drawn")
    }

    fn nodes_of(window: &mut VisualTestContext) -> Vec<Value> {
        window.simulate_accessibility_activation();
        window.run_until_parked();
        let dump = window
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("GPUI dumps the tree");
        let tree: Value = serde_json::from_str(&dump).expect("the dump is JSON");
        tree["nodes"]
            .as_object()
            .expect("the dump has nodes")
            .values()
            .cloned()
            .collect()
    }

    fn labels_with_role(nodes: &[Value], role: &str) -> Vec<String> {
        nodes
            .iter()
            .filter(|node| node["aria"]["role"] == role)
            .filter_map(|node| node["aria"]["label"].as_str().map(str::to_owned))
            .collect()
    }

    #[gpui::test]
    fn the_draft_window_is_its_size(cx: &mut TestAppContext) {
        let mut window = the_window(cx, draft_state());

        let bounds = size_of(&mut window);

        assert!(
            (f32::from(bounds.size.width) - 320.).abs() <= 0.5,
            "{bounds:?}"
        );
        assert!(
            (f32::from(bounds.size.height) - 291.).abs() <= 0.5,
            "{bounds:?}"
        );
    }

    #[gpui::test]
    fn with_nothing_from_the_core_the_window_keeps_its_padding(cx: &mut TestAppContext) {
        let mut window = the_window(cx, DebugState::default());

        let bounds = size_of(&mut window);
        let nodes = nodes_of(&mut window);

        // 1px line, 36px head, 24px of padding, 181px of facts, 1px line.
        assert!(
            (f32::from(bounds.size.height) - 243.).abs() <= 0.5,
            "{bounds:?}"
        );
        assert_eq!(labels_with_role(&nodes, "ListItem"), Vec::<String>::new());
        assert_eq!(labels_with_role(&nodes, "Definition"), [NO_VALUE; 7]);
    }

    #[gpui::test]
    fn a_computer_row_has_the_drafts_columns(cx: &mut TestAppContext) {
        let state = DebugState {
            computers: vec![desk_pc()],
            facts: DebugFacts::default(),
        };
        let mut window = the_window(cx, state);

        assert_part(&mut window, "debug-computer", (13., 49., 294., 20.));
        // The name and the round trip are as tall as their lines and stand in the middle of the row, as in the draft.
        assert_part(&mut window, "debug-name", (43., 49.25, 101.75, 19.5));
        assert_part(&mut window, "sparkline", (154.75, 49., 96., 20.));
        assert_part(&mut window, "debug-latency", (260.75, 50., 46.25, 18.));
    }

    #[gpui::test]
    fn the_facts_stand_in_the_drafts_columns(cx: &mut TestAppContext) {
        let mut window = the_window(cx, draft_state());

        let origin = size_of(&mut window).origin;
        let value = window.debug_bounds("debug-fact-tls").expect("tls is drawn");
        assert!(
            (f32::from(value.origin.x - origin.x) - 57.81).abs() <= 0.5,
            "{value:?}"
        );
        assert!(
            (f32::from(value.origin.y - origin.y) - 122.).abs() <= 0.5,
            "{value:?}"
        );
        assert_part(&mut window, "debug-fact-row-fp", (13., 254., 294., 24.));
        assert_part(&mut window, "debug-copy", (283., 254., 24., 24.));
    }

    #[gpui::test]
    fn an_offline_computer_says_it_has_no_round_trip(cx: &mut TestAppContext) {
        let mut window = the_window(cx, draft_state());

        let nodes = nodes_of(&mut window);

        assert_eq!(
            labels_with_role(&nodes, "ListItem"),
            ["desk-pc 2 ms", "thinkpad \u{2014}"]
        );
    }

    #[test]
    fn close_and_copy_are_drawn_only() {
        let mut close = accesskit::Node::new(Role::Button);
        close_button(Theme::light())
            .into_element()
            .write_a11y_info(&mut close);
        let mut copy = accesskit::Node::new(Role::Button);
        copy_button(Theme::light())
            .into_element()
            .write_a11y_info(&mut copy);

        assert!(close.is_disabled());
        assert_eq!(close.label(), Some("Close debug window"));
        assert!(copy.is_disabled());
        assert_eq!(copy.label(), Some("Copy fingerprint"));
    }
}
