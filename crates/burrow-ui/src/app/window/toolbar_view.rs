//! The toolbar under the title bar of the desk window: the page you are on, where this computer is, the facts worth a
//! glance and the run button.

use saseon::button::height;
use saseon::component::Size;
use saseon::space::Space;
use saseon::styled::Side;
use saseon::text::{NO_VALUE, Step};
use saseon::theme::{Theme, Tone};
use saseon::tooltip::with_tooltip;
use saseon::{
    ActiveTheme as _, AnyElement, App, Icon, IconName, InteractiveElement as _, IntoElement,
    ParentElement as _, Placement, RenderOnce, Role, SharedString, Sizable as _,
    StatefulInteractiveElement as _, Styled as _, ThemeStyled as _, Window, div, px,
};

use super::run_button_view::RunButtonView;
use crate::app::window::Page;
use crate::shared::callback::Callback;
use crate::shared::text::heading;

/// How high the toolbar is: its run button, the room over and under it, and the rule at its bottom.
pub(crate) const TOOLBAR_HEIGHT: f32 = height(Size::Medium) + 2. * Space::Gap.px() + 1.;

/// A character of the mono face is 0.6em wide.
const MONO_CH: f32 = Step::Mono.size() * 0.6;
/// What a fact's icon and the gap after it take besides its value.
const FACT_ICON_AND_GAP: f32 = 16. + Space::Tight.px();

/// What each of the five facts is called to a screen reader, its icon, and how many mono characters its value may take.
/// Every fact keeps its width, so a changing number never moves the run button.
const FACTS: [(IconName, &str, f32); 5] = [
    (IconName::Link, "Connected", 5.),
    (IconName::Cursor, "In control", 10.),
    (IconName::Pulse, "Latency", 5.),
    (IconName::Port, "Port", 5.),
    (IconName::Lock, "Key exchange", 6.),
];

#[derive(IntoElement)]
pub(crate) struct ToolbarView {
    state: ToolbarState,
    /// The run button was held long enough: sharing starts, or stops.
    on_run: Callback<()>,
    /// Where this computer is, beside the page's name; none before the core has presented it.
    place: Option<AnyElement>,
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

impl Running {
    /// What a screen reader hears when it changes: how many computers it is sharing with, or that it is stopped.
    fn said(&self) -> SharedString {
        match self {
            Running::On { said } => said.clone(),
            Running::Off => "Stopped".into(),
        }
    }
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
    pub(crate) fn new(state: ToolbarState, on_run: Callback<()>) -> Self {
        Self {
            state,
            on_run,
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
        let theme = *cx.theme();
        let ToolbarState {
            page,
            sharing: SharingState { running, facts },
        } = self.state;
        let value_tone = match running {
            Running::On { .. } => Tone::Ink,
            Running::Off => Tone::Muted,
        };
        div()
            .debug_selector(|| "window-toolbar".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap_by(Space::Section)
            .pad_x(Space::Margin)
            .pad_y(Space::Gap)
            .rule(Side::Bottom, Tone::Hair, &theme)
            .child(title(page, &theme))
            .children(self.place)
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap_by(Space::Margin)
                    .child(status_line(running.said()))
                    .child(div().flex().items_center().gap_by(Space::Inset).children(
                        FACTS.into_iter().zip(facts.into_values()).enumerate().map(
                            |(index, ((icon, name, chars), value))| Fact {
                                index,
                                icon,
                                name,
                                chars,
                                value,
                                tone: value_tone,
                            },
                        ),
                    ))
                    .child(RunButtonView::new(running, self.on_run)),
            )
    }
}

/// The page's icon and name: the toolbar's heading.
fn title(page: Page, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_by(Space::Gap)
        .child(
            div()
                .debug_selector(|| "toolbar-title-icon".to_owned())
                .child(
                    Icon::new(page.icon())
                        .with_size(Size::Large)
                        .tone(Tone::Ink, theme),
                ),
        )
        .child(heading("toolbar-title-name", 1, page.name(), Step::Heading).tone(Tone::Ink, theme))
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

/// One fact: its icon, always muted, and its value in the mono face, ink while sharing and muted while stopped. Its name
/// is in a tip under it.
#[derive(IntoElement)]
struct Fact {
    index: usize,
    icon: IconName,
    name: &'static str,
    chars: f32,
    value: Option<SharedString>,
    tone: Tone,
}

impl RenderOnce for Fact {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let Self {
            index,
            icon,
            name,
            chars,
            value,
            tone,
        } = self;
        let value = value.unwrap_or_else(|| NO_VALUE.into());
        let id = SharedString::from(format!("toolbar-fact-{index}"));
        let selector = id.clone();
        let fact = div()
            .id(id.clone())
            .debug_selector(move || selector.to_string())
            .role(Role::Label)
            .aria_label(name)
            .aria_value(value.clone())
            .flex()
            .items_center()
            .justify_end()
            .gap_by(Space::Tight)
            .w(px(MONO_CH * chars + FACT_ICON_AND_GAP))
            .step(Step::Mono)
            .tone(tone, &theme)
            .child(Icon::new(icon).with_size(Size::Small))
            .child(div().truncate().child(value));
        with_tooltip(fact, id, name, Placement::Bottom, false, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use saseon::theme::{Scheme, ThemeMode};
    use saseon::{Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext};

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

    /// The toolbar in a window as wide as the desk's, with a state the test can swap.
    struct Probe {
        make: fn() -> ToolbarState,
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(1310.)).child(ToolbarView::new(
                (self.make)(),
                Box::new(|(): &(), _, _| {}),
            ))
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
        let boxes = |window: &mut VisualTestContext| -> Vec<Bounds<Pixels>> {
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
    }

    #[test]
    fn a_screen_reader_hears_whether_it_shares() {
        assert_eq!(sharing().sharing.running.said(), "Sharing with 1 of 2");
        assert_eq!(stopped().sharing.running.said(), "Stopped");
    }
}
