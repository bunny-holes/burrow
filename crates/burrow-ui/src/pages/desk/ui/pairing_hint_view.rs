use burrow_domain::PairingCode;
use gpui::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, svg,
};
use saseon::assets::Icon;
use saseon::theme::{MONO, SANS, Theme};

/// A computer placed here that waits for its user to type this computer's code there.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PairingHintState {
    pub(crate) name: SharedString,
    pub(crate) code: PairingCode,
}

/// The draft's `h-7` line under the board, kept while empty so nothing moves when it fills.
const HEIGHT: f32 = 28.;
const TEXT_SIZE: f32 = 14.;
const ICON: f32 = 18.;

/// The line under the board: the other half of pairing is at the other computer, so it says what to type there.
#[derive(IntoElement)]
pub(crate) struct PairingHintView {
    state: Option<PairingHintState>,
}

impl PairingHintView {
    pub(crate) fn new(state: Option<PairingHintState>) -> Self {
        Self { state }
    }
}

impl RenderOnce for PairingHintView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .debug_selector(|| "desk-hint".to_owned())
            .h(px(HEIGHT))
            .flex()
            .items_center()
            .when_some(self.state, |line, state| line.child(hint(state, theme)))
    }
}

fn hint(PairingHintState { name, code }: PairingHintState, theme: Theme) -> impl IntoElement {
    // The icon and the words are what the eye reads; a screen reader hears the sentence.
    let said = SharedString::from(format!("Enter {code} on {name} to pair."));
    div()
        .id("pairing-hint")
        .role(Role::Status)
        .aria_label(said)
        .debug_selector(|| "pairing-hint".to_owned())
        .flex()
        .items_center()
        .gap(px(8.))
        .font_family(SANS)
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_SIZE * 1.5))
        .text_color(theme.ink)
        .child(
            svg()
                .path(Icon::Link.path())
                .size(px(ICON))
                .flex_none()
                .text_color(theme.ink),
        )
        .child("Enter")
        .child(div().font_family(MONO).child(code.to_string()))
        .child(SharedString::from(format!("on {name}")))
}
