//! The toolbar under the title bar of the desk window: the page you are on, the facts worth a glance and the run
//! button, as the draft's `AppWindow` draws them.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px, svg,
};

use crate::app::window::Page;
use crate::shared::a11y::disabled;
use crate::shared::assets::Icon;
use crate::shared::theme::{DISPLAY, MONO, Theme};
use crate::shared::ui::tip::Tip;

/// The power button's 48px and 16px above and below it, then the 1px line under the row.
const HEIGHT: f32 = 81.;
const TITLE_ICON_SIZE: f32 = 28.;
const TITLE_SIZE: f32 = 26.;
const FACT_ICON_SIZE: f32 = 16.;
const RUN_SIZE: f32 = 48.;
const RUN_ICON_SIZE: f32 = 22.;

const FACT_SIZE: f32 = 13.;
/// The draft's `ch` for its 13px mono text: a character of the mono font is 0.6em wide.
const MONO_CH: f32 = FACT_SIZE * 0.6;
/// What a fact's icon and the gap after it take besides its value.
const FACT_ICON_AND_GAP: f32 = FACT_ICON_SIZE + 6.;

/// What each of the five facts is called to a screen reader, its icon, and how many mono characters its value may take.
/// Every fact keeps its width, so a changing number never moves the run button.
const FACTS: [(Icon, &str, f32); 5] = [
    (Icon::Link, "Connected", 5.),
    (Icon::Cursor, "In control", 10.),
    (Icon::Pulse, "Latency", 5.),
    (Icon::Port, "Port", 5.),
    (Icon::Lock, "Key exchange", 6.),
];

/// A fact the core does not have, or has not got going yet.
const NO_VALUE: &str = "\u{2014}";

/// The toolbar under the title bar: the page you are on, the facts worth a glance, and the run button.
#[derive(IntoElement)]
pub(crate) struct ToolbarView {
    state: ToolbarState,
}

pub(crate) struct ToolbarState {
    pub(crate) page: Page,
    pub(crate) sharing: SharingState,
}

/// What the toolbar says of sharing: whether this computer is, and the facts beside it. The default is what the app shows
/// before the core has presented anything: stopped, with no facts.
#[derive(Clone, Default)]
pub(crate) struct SharingState {
    pub(crate) running: Running,
    pub(crate) facts: ToolbarFacts,
}

/// Whether this computer is sharing its keyboard and mouse.
#[derive(Clone, Default)]
pub(crate) enum Running {
    /// Sharing, with the line a screen reader reads out (`Sharing with 1 of 2`).
    On { said: SharedString },
    #[default]
    Off,
}

/// The five facts, already worded. `None` is a fact the core does not have; it shows as a dash.
#[derive(Clone, Default)]
pub(crate) struct ToolbarFacts {
    pub(crate) connected: Option<SharedString>,
    pub(crate) in_control: Option<SharedString>,
    pub(crate) latency: Option<SharedString>,
    pub(crate) port: Option<SharedString>,
    pub(crate) key_exchange: Option<SharedString>,
}

impl ToolbarFacts {
    /// In the order of `FACTS`.
    fn into_values(self) -> [Option<SharedString>; 5] {
        [
            self.connected,
            self.in_control,
            self.latency,
            self.port,
            self.key_exchange,
        ]
    }
}

impl ToolbarView {
    pub(crate) fn new(state: ToolbarState) -> Self {
        Self { state }
    }
}

impl RenderOnce for ToolbarView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let ToolbarState {
            page,
            sharing: SharingState { running, facts },
        } = self.state;
        let said = match &running {
            Running::On { said } => said.clone(),
            Running::Off => "Stopped".into(),
        };
        div()
            .debug_selector(|| "window-toolbar".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEIGHT))
            .px(px(20.))
            .py(px(16.))
            .border_b_1()
            .border_color(theme.hair)
            .child(title(page, theme))
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .child(status_line(said))
                    .child(fact_row(facts, &running, theme))
                    .child(run_button(&running, theme)),
            )
    }
}

/// The page's icon and name: the toolbar's heading.
fn title(page: Page, theme: Theme) -> impl IntoElement {
    div()
        .id("toolbar-title")
        .role(Role::Heading)
        .aria_level(1)
        .aria_label(page.name())
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .debug_selector(|| "toolbar-title-icon".to_owned())
                .size(px(TITLE_ICON_SIZE))
                .flex_none()
                .child(
                    svg()
                        .path(page.icon().path())
                        .size(px(TITLE_ICON_SIZE))
                        .text_color(theme.ink),
                ),
        )
        .child(
            div()
                .debug_selector(|| "toolbar-title-name".to_owned())
                .font_family(DISPLAY)
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(TITLE_SIZE))
                .text_color(theme.ink)
                .child(page.name()),
        )
}

/// What a screen reader hears when the state changes, and nothing is drawn: the draft's `sr-only` status.
fn status_line(said: SharedString) -> impl IntoElement {
    div()
        .id("toolbar-status")
        .role(Role::Status)
        .aria_label(said)
        .absolute()
        .size(px(0.))
}

/// The five facts, in the mono font. They are in the ink colour while sharing and muted while stopped; their icons are
/// always muted.
fn fact_row(facts: ToolbarFacts, running: &Running, theme: Theme) -> impl IntoElement {
    let value_color = match running {
        Running::On { .. } => theme.ink,
        Running::Off => theme.muted,
    };
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .font_family(MONO)
        .text_size(px(FACT_SIZE))
        .font_weight(FontWeight::NORMAL)
        .line_height(px(FACT_SIZE * 1.5))
        .text_color(value_color)
        .children(FACTS.into_iter().zip(facts.into_values()).enumerate().map(
            |(index, ((icon, name, chars), value))| Fact {
                index,
                icon,
                name,
                chars,
                value,
                theme,
            },
        ))
}

/// One fact. While the pointer is on it, its name floats under it.
#[derive(IntoElement)]
struct Fact {
    index: usize,
    icon: Icon,
    name: &'static str,
    chars: f32,
    value: Option<SharedString>,
    theme: Theme,
}

impl RenderOnce for Fact {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            index,
            icon,
            name,
            chars,
            value,
            theme,
        } = self;
        let value = value.unwrap_or_else(|| NO_VALUE.into());
        let hovered = window.use_keyed_state(("toolbar-fact-hover", index), cx, |_, _| false);
        let named = *hovered.read(cx);
        div()
            .id(SharedString::from(format!("toolbar-fact-{index}")))
            .debug_selector(|| format!("toolbar-fact-{index}"))
            .role(Role::Label)
            .aria_label(name)
            .aria_value(value.clone())
            .relative()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(6.))
            .w(px(MONO_CH * chars + FACT_ICON_AND_GAP))
            .on_hover(move |&on, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = on;
                    cx.notify();
                });
            })
            .child(
                svg()
                    .path(icon.path())
                    .size(px(FACT_ICON_SIZE))
                    .flex_none()
                    .text_color(theme.muted),
            )
            .child(div().truncate().child(value))
            .when(named, |fact| fact.child(Tip::new(name)))
    }
}

/// The run button shows the state like a power switch: the power sign in the accent while sharing, a bare ring while
/// stopped. It is drawn only: holding it does nothing until the core can share, and it is reported disabled.
fn run_button(running: &Running, theme: Theme) -> impl IntoElement {
    let (id, name, hint, icon) = match running {
        Running::On { .. } => ("run-stop", "Stop", "Hold to stop", Icon::Power),
        Running::Off => ("run-start", "Start", "Hold to start", Icon::Off),
    };
    let (border, fill, icon_color) = match running {
        Running::On { .. } => (theme.accent, theme.accent, theme.onaccent),
        Running::Off => (theme.ink, theme.panel, theme.muted),
    };
    disabled(
        div()
            .id(id)
            .debug_selector(|| "toolbar-run".to_owned())
            .role(Role::Button)
            .aria_label(name)
            .aria_description(hint)
            .size(px(RUN_SIZE))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(border)
            .bg(fill)
            .child(
                svg()
                    .path(icon.path())
                    .size(px(RUN_ICON_SIZE))
                    .text_color(icon_color),
            ),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Element, Pixels, Render, TestAppContext};

    use super::*;

    fn sharing() -> ToolbarState {
        ToolbarState {
            page: Page::Desk,
            sharing: SharingState {
                running: Running::On {
                    said: "Sharing with 1 of 2".into(),
                },
                facts: ToolbarFacts {
                    connected: Some("1/2".into()),
                    in_control: Some("studio-mac".into()),
                    latency: Some("2 ms".into()),
                    port: Some("24801".into()),
                    key_exchange: Some("ML-KEM".into()),
                },
            },
        }
    }

    fn stopped() -> ToolbarState {
        ToolbarState {
            page: Page::Desk,
            sharing: SharingState {
                running: Running::Off,
                facts: ToolbarFacts {
                    connected: Some("0/2".into()),
                    port: Some("24801".into()),
                    key_exchange: Some("ML-KEM".into()),
                    ..ToolbarFacts::default()
                },
            },
        }
    }

    /// The toolbar in a window as wide as the draft's, with a state the test can swap.
    struct Probe {
        make: fn() -> ToolbarState,
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(1310.)).child(ToolbarView::new((self.make)()))
        }
    }

    /// The boxes that must not move when the toolbar changes state.
    const STILL: [&str; 7] = [
        "toolbar-title-icon",
        "toolbar-fact-0",
        "toolbar-fact-1",
        "toolbar-fact-2",
        "toolbar-fact-3",
        "toolbar-fact-4",
        "toolbar-run",
    ];

    #[gpui::test]
    fn the_toolbar_stays_still_between_sharing_and_stopped(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (probe, window) = cx.add_window_view(|_, _| Probe { make: sharing });
        window.run_until_parked();
        let boxes = |window: &mut gpui::VisualTestContext| -> Vec<Bounds<Pixels>> {
            STILL
                .map(|key| {
                    window
                        .debug_bounds(key)
                        .unwrap_or_else(|| panic!("the toolbar draws {key}"))
                })
                .to_vec()
        };
        let while_sharing = boxes(window);

        probe.update(window, |probe, cx| {
            probe.make = stopped;
            cx.notify();
        });
        window.run_until_parked();

        assert_eq!(boxes(window), while_sharing);
        assert_eq!(
            window.debug_bounds("toolbar-run").map(|run| run.size.width),
            Some(px(48.))
        );
    }

    #[gpui::test]
    fn the_run_button_is_reported_disabled_whether_it_shows_start_or_stop() {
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

            run_button(&running, Theme::light())
                .into_element()
                .write_a11y_info(&mut node);

            assert!(node.is_disabled(), "{name} is disabled");
            assert_eq!(node.label(), Some(name));
            assert_eq!(node.description(), Some(hint));
        }
    }
}
