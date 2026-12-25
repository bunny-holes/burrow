//! The toolbar under the title bar of the desk window: the page you are on, the facts worth a glance and the run
//! button, as the draft's `AppWindow` draws them.

use saseon::IconName;
use saseon::prelude::FluentBuilder as _;
use saseon::text::NO_VALUE;
use saseon::theme::{DISPLAY, MONO, Theme};
use saseon::tooltip::Tooltip;
use saseon::{
    AnyElement, App, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px, svg,
};

use super::run_button_view::{RunActions, RunButtonView, RunLook};
use crate::app::window::Page;

/// The power button's 48px and 16px above and below it, then the 1px line under the row.
const HEIGHT: f32 = 81.;
const TITLE_ICON_SIZE: f32 = 28.;
const TITLE_SIZE: f32 = 26.;
const FACT_ICON_SIZE: f32 = 16.;

const FACT_SIZE: f32 = 13.;
/// The draft's `ch` for its 13px mono text: a character of the mono font is 0.6em wide.
const MONO_CH: f32 = FACT_SIZE * 0.6;
/// What a fact's icon and the gap after it take besides its value.
const FACT_ICON_AND_GAP: f32 = FACT_ICON_SIZE + 6.;

/// What each of the five facts is called to a screen reader, its icon, and how many mono characters its value may take.
/// Every fact keeps its width, so a changing number never moves the run button.
const FACTS: [(IconName, &str, f32); 5] = [
    (IconName::Link, "Connected", 5.),
    (IconName::Cursor, "In control", 10.),
    (IconName::Pulse, "Latency", 5.),
    (IconName::Port, "Port", 5.),
    (IconName::Lock, "Key exchange", 6.),
];

/// The toolbar under the title bar: the page you are on, the facts worth a glance, and the run button.
#[derive(IntoElement)]
pub(crate) struct ToolbarView {
    state: ToolbarState,
    run: RunActions,
    /// Where this computer is, beside the page's name; none before the core has presented it.
    place: Option<AnyElement>,
}

pub(crate) struct ToolbarState {
    pub(crate) page: Page,
    pub(crate) sharing: SharingState,
    /// What the run button looks like now: held, hinted, with the pointer on it.
    pub(crate) run: RunLook,
    /// The run button's focus, when the Screen must hear it go. A story gives none.
    pub(crate) run_focus: Option<FocusHandle>,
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
    pub(crate) fn new(state: ToolbarState, run: RunActions) -> Self {
        Self {
            state,
            run,
            place: None,
        }
    }

    pub(crate) fn place(mut self, place: impl IntoElement) -> Self {
        self.place = Some(place.into_any_element());
        self
    }
}

impl RenderOnce for ToolbarView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let ToolbarState {
            page,
            sharing: SharingState { running, facts },
            run,
            run_focus,
        } = self.state;
        let said = spoken(&running, run.hint.is_some());
        div()
            .debug_selector(|| "window-toolbar".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEIGHT))
            .px(px(20.))
            .py(px(16.))
            .border_b_1()
            .border_color(theme.hair())
            .child(title(page, &theme))
            .children(self.place.map(|place| div().ml(px(28.)).child(place)))
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .child(status_line(said))
                    .child(fact_row(facts, &running, &theme))
                    .child(RunButtonView::new(
                        running.clone(),
                        run,
                        run_focus,
                        self.run,
                    )),
            )
    }
}

/// The page's icon and name: the toolbar's heading.
fn title(page: Page, theme: &Theme) -> impl IntoElement {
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
                        .text_color(theme.ink()),
                ),
        )
        .child(
            div()
                .debug_selector(|| "toolbar-title-name".to_owned())
                .font_family(DISPLAY)
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(px(TITLE_SIZE))
                .text_color(theme.ink())
                .child(page.name()),
        )
}

/// What the status line says: how many computers it is sharing with, or that it is stopped, or, for as long as a hold that
/// ended early is remembered, what the draft's `holdHint` says.
fn spoken(running: &Running, hinted: bool) -> SharedString {
    match (running, hinted) {
        (Running::On { .. }, true) => "Keep holding to stop".into(),
        (Running::Off, true) => "Keep holding to start".into(),
        (Running::On { said }, false) => said.clone(),
        (Running::Off, false) => "Stopped".into(),
    }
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
fn fact_row(facts: ToolbarFacts, running: &Running, theme: &Theme) -> impl IntoElement {
    let value_color = match running {
        Running::On { .. } => theme.ink(),
        Running::Off => theme.muted(),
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
                theme: *theme,
            },
        ))
}

/// One fact. While the pointer is on it, its name floats under it.
#[derive(IntoElement)]
struct Fact {
    index: usize,
    icon: IconName,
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
                    .text_color(theme.muted()),
            )
            .child(div().truncate().child(value))
            .when(named, |fact| fact.child(Tooltip::new(name)))
    }
}

#[cfg(test)]
mod tests {
    use saseon::{Bounds, Context, Pixels, Render, TestAppContext};

    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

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
            run: RunLook::default(),
            run_focus: None,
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
            run: RunLook::default(),
            run_focus: None,
        }
    }

    /// The toolbar in a window as wide as the draft's, with a state the test can swap.
    struct Probe {
        make: fn() -> ToolbarState,
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(1310.))
                .child(ToolbarView::new((self.make)(), RunActions::idle()))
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

    #[saseon::test]
    fn the_toolbar_stays_still_between_sharing_and_stopped(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (probe, window) = cx.add_window_view(|_, _| Probe { make: sharing });
        window.run_until_parked();
        let boxes = |window: &mut saseon::VisualTestContext| -> Vec<Bounds<Pixels>> {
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

    #[test]
    fn the_status_line_says_to_keep_holding_for_as_long_as_a_short_press_is_remembered() {
        let sharing = Running::On {
            said: "Sharing with 1 of 2".into(),
        };

        assert_eq!(spoken(&sharing, false), "Sharing with 1 of 2");
        assert_eq!(spoken(&sharing, true), "Keep holding to stop");
        assert_eq!(spoken(&Running::Off, false), "Stopped");
        assert_eq!(spoken(&Running::Off, true), "Keep holding to start");
    }
}
