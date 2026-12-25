//! The controls of the settings page. Every one is drawn only (`design/UI.md`, "Porting the draft"): it is disabled, as a
//! screen reader is told, until the feature it sets comes.

use saseon::a11y::static_text;
use saseon::button::{Toggle, ToggleGroup};
use saseon::component::Size;
use saseon::input::{InputState, NumberInput};
use saseon::space::Space;
use saseon::text::{NO_VALUE, Step};
use saseon::theme::Tone;
use saseon::{
    ActiveTheme as _, App, Disableable as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Sizable as _, ThemeStyled as _, Window, div,
};

use super::settings_view::PortLook;

/// Auto or Manual, one of them chosen. Neither is while the core has no port.
pub(super) fn port_choice(port: PortLook) -> ToggleGroup {
    ToggleGroup::new("settings-port-choice")
        .accessibility_label("Port")
        .segmented()
        .single()
        .with_size(Size::Small)
        .disabled(true)
        .child(
            Toggle::new("settings-port-auto")
                .label("Auto")
                .checked(matches!(port, PortLook::Auto { .. })),
        )
        .child(
            Toggle::new("settings-port-manual")
                .label("Manual")
                .checked(matches!(port, PortLook::Manual(_))),
        )
}

/// The ports Burrow takes in Auto, or a dash while the core has none. Which one is free is Burrow's business, so it has no
/// control.
#[derive(IntoElement)]
pub(super) struct PortRange(pub(super) PortLook);

impl RenderOnce for PortRange {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (shown, said) = match self.0 {
            PortLook::Auto { first, last } => {
                let range = format!("{first}\u{2013}{last}");
                let said = format!(
                    "{range}: Burrow takes a free one of these, and the other computer finds it by itself"
                );
                (SharedString::from(range), SharedString::from(said))
            }
            PortLook::Unknown | PortLook::Manual(_) => (NO_VALUE.into(), NO_VALUE.into()),
        };
        static_text(
            "settings-port-range",
            said,
            div()
                .pad_y(Space::Near)
                .step(Step::Mono)
                .tone(Tone::Muted, cx.theme())
                .child(shown),
        )
    }
}

/// A number with its unit. A value the core does not know is an empty field.
#[derive(IntoElement)]
pub(super) struct NumberField {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) value: Option<u32>,
    pub(super) unit: &'static str,
}

impl RenderOnce for NumberField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            name,
            value,
            unit,
        } = self;
        let written = value.map_or_default(|value| value.to_string());
        // The field keeps its text, so another value is another field while nobody types in it.
        let key = SharedString::from(format!("{id}-{written}"));
        let field = window.use_keyed_state(key, cx, |window, cx| {
            InputState::new(window, cx).default_value(written)
        });
        NumberInput::new(&field)
            .accessibility_label(name)
            .suffix(
                div()
                    .step(Step::Small)
                    .tone(Tone::Muted, cx.theme())
                    .child(unit),
            )
            .disabled(true)
    }
}
