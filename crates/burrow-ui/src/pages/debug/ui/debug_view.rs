//! The debug window's view.

use crate::shared::callback::Callback;
use saseon::IconName;
use saseon::WindowBorder;
use saseon::a11y::{disabled, static_text};
use saseon::draw::{Cut, focus_ring, focus_visible, live_ring, offline_ring, plate};
use saseon::label::Label;
use saseon::text::NO_VALUE;
use saseon::theme::{MONO, SANS, Theme};
use saseon::{
    App, ClickEvent, CursorStyle, Div, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, RenderOnce, Role, SharedString, Size, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, size, svg,
};

use super::sparkline::sparkline;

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

/// What the debug window tells its owner.
pub(crate) struct DebugActions {
    /// The close button was pressed.
    pub(crate) on_close: Callback<ClickEvent>,
}

const WIDTH: f32 = 320.;
/// The window plate's line, which takes 1px of the window on every side.
const LINE: f32 = 1.;
/// The window's top right corner is cut this much.
const CUT: f32 = 14.;
const HEAD_HEIGHT: f32 = 36.;
const HEAD_ICON: f32 = 16.;
const BUTTON_SIZE: f32 = 28.;
const COPY_SIZE: f32 = 24.;
const COPY_ICON: f32 = 14.;
/// The padding of the computers and of the facts.
const PADDING: f32 = 12.;
/// A computer's line, as tall as its ring's cell, and the space between two lines.
const COMPUTER_HEIGHT: f32 = 20.;
const COMPUTER_GAP: f32 = 8.;
const RING_SIZE: f32 = 16.;
/// The ring's cell, the name, the graph and the round trip: the gap the draft puts between them.
const COLUMN_GAP: f32 = 10.;
const RING_CELL: f32 = 20.;
/// The round trip's cell: the draft's `5ch`, which it counts in the list's own font, 46.25px.
const LATENCY_CELL: f32 = 46.25;
const NAME_SIZE: f32 = 13.;
const FACT_SIZE: f32 = 12.;
/// How many facts come before the fingerprint, which is the last line.
const FACT_COUNT: usize = 6;
/// The space between two facts.
const FACT_GAP: f32 = 4.;
/// The width of a fact's name: the draft's column is as wide as its longest, four letters of 7.2px.
const FACT_TERM_WIDTH: f32 = 28.8;

/// The size of a window that shows exactly `state`: the width is fixed and the height follows the computers. The facts
/// do not change its height, since each has its line whether it is known or not.
pub(crate) fn debug_window_size(state: &DebugState) -> Size<Pixels> {
    let lines = state.computers.len();
    let computers = if lines == 0 {
        2. * PADDING
    } else {
        // Each line is a cell, and the gaps are between them.
        #[expect(clippy::cast_precision_loss, reason = "a handful of computers")]
        let lines = lines as f32;
        2. * PADDING + lines * COMPUTER_HEIGHT + (lines - 1.) * COMPUTER_GAP
    };
    #[expect(clippy::cast_precision_loss, reason = "six facts")]
    let fact_lines = FACT_COUNT as f32;
    let facts =
        LINE + 2. * PADDING + fact_lines * (FACT_SIZE * 1.5) + COPY_SIZE + fact_lines * FACT_GAP;
    size(px(WIDTH), px(LINE + HEAD_HEIGHT + computers + facts + LINE))
}

/// The debug window's edge, which saseon's root draws round the view: cut at the top right and with no marks.
pub(crate) fn debug_border(border: WindowBorder) -> WindowBorder {
    border.cut(Cut::top_right(CUT)).marks(false)
}

/// The draft's debug window: a head over the computers and their round trips, over the facts. The head moves the window
/// and closes it; Copy is drawn only, since the clipboard is reached in a later step.
#[derive(IntoElement)]
pub(crate) struct DebugView {
    state: DebugState,
    actions: DebugActions,
}

impl DebugView {
    pub(crate) fn new(state: DebugState, actions: DebugActions) -> Self {
        Self { state, actions }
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
            .w_full()
            .flex()
            .flex_col()
            .text_color(theme.ink())
            .child(head(self.actions, &theme))
            .child(computers(&self.state.computers, &theme))
            .child(facts(&self.state.facts, &theme))
    }
}

/// The head's cut corner: the window's cut less the line, which the hover colour must not paint over. The window's cut
/// is `CUT` from its outer edge, and the head stands 1px inside it, so the line's inner edge cuts 13.5 from the head's.
const HEAD_CUT: f32 = 13.5;

/// The head: a handle that moves the window, with the name on it, and the close button beside it, not on it, so
/// pressing the button does not move the window. The whole head takes the hover colour, as in the draft.
fn head(actions: DebugActions, theme: &Theme) -> impl IntoElement {
    let DebugActions { on_close } = actions;
    div()
        .group("debug-head")
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(px(HEAD_HEIGHT))
        .pr(px(4.))
        .border_b_1()
        .border_color(theme.hair())
        .child(
            // Hidden until the pointer is on the head. It is a child so that it takes the head's cut corner.
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .invisible()
                .group_hover("debug-head", saseon::Styled::visible)
                .child(plate(Cut::top_right(HEAD_CUT), Some(theme.panel2()), None)),
        )
        .child(
            div()
                .id("debug-handle")
                .debug_selector(|| "debug-handle".into())
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .pl(px(PADDING))
                .cursor(CursorStyle::OpenHand)
                .active(|style| style.cursor(CursorStyle::ClosedHand))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                .child(
                    svg()
                        .path(IconName::Pulse.path())
                        .size(px(HEAD_ICON))
                        .flex_none()
                        .text_color(theme.ink()),
                )
                .child(static_text(
                    "debug-title",
                    "Debug",
                    Label::micro("DEBUG").text_color(theme.ink()),
                )),
        )
        .child(CloseButton {
            on_close,
            theme: *theme,
        })
}

/// The head's close button: a stop of the Tab key, with a ring while the keyboard has the focus. Enter and Space on it
/// arrive as a click.
#[derive(IntoElement)]
struct CloseButton {
    on_close: Callback<ClickEvent>,
    theme: Theme,
}

impl RenderOnce for CloseButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { on_close, theme } = self;
        // Kept under a key of its own, not the element's id, which it would share a scope with.
        let focus = window
            .use_keyed_state("debug-close-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let ring = focus_visible(&focus, window);
        close_frame(&theme)
            .track_focus(&focus.tab_stop(true))
            .relative()
            .cursor_pointer()
            .on_click(move |event, window, cx| on_close(event, window, cx))
            .children(ring.then(|| focus_ring(Cut::default(), theme.ring())))
    }
}

/// The close button without its focus, which needs the window.
fn close_frame(theme: &Theme) -> Stateful<Div> {
    div()
        .id("close-debug")
        .debug_selector(|| "debug-close".into())
        .role(Role::Button)
        .aria_label("Close debug window")
        .group("debug-close")
        .flex_none()
        .size(px(BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(IconName::Close.path())
                .size(px(HEAD_ICON))
                .flex_none()
                .text_color(theme.muted())
                // The icon is what changes colour, so the hover is the button's but the style is the icon's.
                .group_hover("debug-close", move |style| style.text_color(theme.ink())),
        )
}

fn computers(computers: &[DebugComputer], theme: &Theme) -> impl IntoElement {
    div()
        .id("debug-computers")
        .role(Role::List)
        .flex()
        .flex_col()
        .gap(px(COMPUTER_GAP))
        .p(px(PADDING))
        .children(
            computers
                .iter()
                .enumerate()
                .map(|(index, computer)| computer_row(index, computer, theme)),
        )
}

fn computer_row(index: usize, computer: &DebugComputer, theme: &Theme) -> impl IntoElement {
    let (ring, samples, latency, color) = match &computer.link {
        ComputerLink::Live { latency, samples } => (
            live_ring(RING_SIZE, theme.ink()).into_any_element(),
            samples.clone(),
            latency.clone(),
            theme.ink(),
        ),
        ComputerLink::Measuring => (
            live_ring(RING_SIZE, theme.ink()).into_any_element(),
            Vec::new(),
            SharedString::from(NO_VALUE),
            theme.muted(),
        ),
        ComputerLink::Offline => (
            offline_ring(RING_SIZE, theme.ink()).into_any_element(),
            Vec::new(),
            SharedString::from(NO_VALUE),
            theme.muted(),
        ),
    };
    div()
        .id(("debug-computer", index))
        .debug_selector(|| "debug-computer".into())
        .role(Role::ListItem)
        .aria_label(format!("{} {latency}", computer.name))
        .flex()
        .items_center()
        .h(px(COMPUTER_HEIGHT))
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
        .child(sparkline(samples, theme.accent(), theme.faint()))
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

fn facts(facts: &DebugFacts, theme: &Theme) -> impl IntoElement {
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
        .gap(px(FACT_GAP))
        .p(px(PADDING))
        .border_t_1()
        .border_color(theme.hair())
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

fn fact_term(index: usize, name: &'static str, theme: &Theme) -> impl IntoElement {
    div()
        .id(("fact-term", index))
        .role(Role::Term)
        .aria_label(name)
        .flex_none()
        .w(px(FACT_TERM_WIDTH))
        .text_color(theme.muted())
        .child(name)
}

fn fact_row(
    index: usize,
    name: &'static str,
    value: Option<&SharedString>,
    theme: &Theme,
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
                .text_color(theme.ink())
                .child(value),
        )
}

/// The fingerprint is the one fact with a button: it can be copied, to compare it on another computer.
fn fingerprint_row(index: usize, value: Option<&SharedString>, theme: &Theme) -> impl IntoElement {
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
                .text_color(theme.ink())
                .child(div().min_w(px(0.)).truncate().child(value))
                .child(copy_button(theme)),
        )
}

fn copy_button(theme: &Theme) -> impl IntoElement {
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
                    .path(IconName::Copy.path())
                    .size(px(COPY_ICON))
                    .flex_none()
                    .text_color(theme.muted()),
            ),
    )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use saseon::{
        Bounds, Context, Element as _, Modifiers, Pixels, Render, TestAppContext, VisualTestContext,
    };
    use serde_json::Value;

    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

    /// The window's owner: it keeps how many times the close button told it.
    struct Page {
        state: DebugState,
        closed: Rc<Cell<usize>>,
    }

    impl Render for Page {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let closed = Rc::clone(&self.closed);
            let actions = DebugActions {
                on_close: Box::new(move |_, _, _| closed.set(closed.get() + 1)),
            };
            // As the window stands: saseon's root draws the edge round the view, as wide as the window.
            // The page fills the window, so the window's box inside it takes the height of what it holds.
            div().child(
                div().w(px(WIDTH)).child(
                    debug_border(WindowBorder::new().maximized(false))
                        .child(DebugView::new(self.state.clone(), actions)),
                ),
            )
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
        the_window_counting_closes(cx, state, Rc::default())
    }

    fn the_window_counting_closes(
        cx: &mut TestAppContext,
        state: DebugState,
        closed: Rc<Cell<usize>>,
    ) -> VisualTestContext {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (_page, window) = cx.add_window_view(|_, _| Page { state, closed });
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
            .debug_bounds("window-frame")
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
        window
            .debug_bounds("window-frame")
            .expect("the window is drawn")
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

    #[saseon::test]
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

    #[saseon::test]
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

    #[saseon::test]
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

    #[saseon::test]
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

    #[saseon::test]
    fn a_computer_being_measured_shows_a_live_ring_and_a_dash(cx: &mut TestAppContext) {
        let state = DebugState {
            computers: vec![DebugComputer {
                name: "desk-pc".into(),
                link: ComputerLink::Measuring,
            }],
            facts: DebugFacts::default(),
        };
        let mut window = the_window(cx, state);

        let nodes = nodes_of(&mut window);

        assert_eq!(labels_with_role(&nodes, "ListItem"), ["desk-pc \u{2014}"]);
        assert!(
            window.debug_bounds("debug-latency").is_some(),
            "the round trip's cell is drawn, with a dash in it"
        );
    }

    #[saseon::test]
    fn an_offline_computer_says_it_has_no_round_trip(cx: &mut TestAppContext) {
        let mut window = the_window(cx, draft_state());

        let nodes = nodes_of(&mut window);

        assert_eq!(
            labels_with_role(&nodes, "ListItem"),
            ["desk-pc 2 ms", "thinkpad \u{2014}"]
        );
    }

    #[test]
    fn copy_is_drawn_only_and_close_is_not() {
        let mut close = accesskit::Node::new(Role::Button);
        close_frame(&Theme::new(&Scheme::SASEON, ThemeMode::Light)).write_a11y_info(&mut close);
        let mut copy = accesskit::Node::new(Role::Button);
        copy_button(&Theme::new(&Scheme::SASEON, ThemeMode::Light))
            .into_element()
            .write_a11y_info(&mut copy);

        assert!(!close.is_disabled());
        assert_eq!(close.label(), Some("Close debug window"));
        assert!(copy.is_disabled());
        assert_eq!(copy.label(), Some("Copy fingerprint"));
    }

    #[saseon::test]
    fn pressing_close_tells_the_owner(cx: &mut TestAppContext) {
        let closed = Rc::new(Cell::new(0));
        let mut window = the_window_counting_closes(cx, DebugState::default(), Rc::clone(&closed));
        let button = window.debug_bounds("debug-close").expect("close is drawn");
        assert_eq!(closed.get(), 0);

        window.simulate_click(button.center(), Modifiers::none());
        window.run_until_parked();

        assert_eq!(closed.get(), 1);
    }

    #[saseon::test]
    fn the_handle_and_the_button_share_the_head(cx: &mut TestAppContext) {
        let mut window = the_window(cx, DebugState::default());

        // The head stands inside the plate's line: the handle starts at the head's left and ends where the button, 4px
        // from the head's right, begins. The button is not on the handle, so pressing it does not move the window; the
        // test platform cannot move a window, so that is all a test can say of it.
        assert_part(&mut window, "debug-handle", (1., 1., 286., 35.));
        assert_part(&mut window, "debug-close", (287., 4.5, 28., 28.));
    }

    #[saseon::test]
    fn the_window_size_follows_its_computers(cx: &mut TestAppContext) {
        for (state, expected) in [
            (DebugState::default(), (320., 243.)),
            (draft_state(), (320., 291.)),
        ] {
            let size = debug_window_size(&state);
            assert_eq!(
                (f32::from(size.width), f32::from(size.height)),
                expected,
                "{state:?}"
            );

            let mut window = the_window(cx, state);
            let drawn = size_of(&mut window).size;
            assert!(
                (f32::from(drawn.width) - f32::from(size.width)).abs() <= 0.5
                    && (f32::from(drawn.height) - f32::from(size.height)).abs() <= 0.5,
                "the window draws {drawn:?}, its size says {size:?}"
            );
        }
    }
}
