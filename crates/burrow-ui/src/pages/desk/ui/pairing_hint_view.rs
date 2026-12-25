use burrow_domain::PairingCode;
use saseon::IconName;
use saseon::theme::{MONO, SANS, Theme};
use saseon::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, svg,
};

/// What the line under the board says of pairing.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum PairingHintState {
    /// A computer placed here waits for its user to type this computer's code there.
    Code {
        name: SharedString,
        code: PairingCode,
    },
    /// The desks of a pair disagree on where the two stand: what is wrong and what settles it.
    Disagreeing { said: SharedString },
}

/// The draft's `h-7` line under the board, kept while empty so nothing moves when it fills. A sentence of desks that
/// disagree may wrap, and the line grows with it.
const HEIGHT: f32 = 28.;
const TEXT_SIZE: f32 = 14.;
const ICON: f32 = 18.;

/// The line under the board: the other half of pairing is at the other computer, so it says what to type there, or
/// what keeps the two desks apart.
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
            .min_h(px(HEIGHT))
            .flex()
            .items_center()
            .when_some(self.state, |line, state| {
                line.child(match state {
                    PairingHintState::Code { name, code } => code_hint(&name, code, &theme),
                    PairingHintState::Disagreeing { said } => disagreeing_hint(said, &theme),
                })
            })
    }
}

/// The line's icon and words, read by the eye; a screen reader hears `said`.
fn hint(icon: IconName, said: SharedString, theme: &Theme) -> saseon::Stateful<saseon::Div> {
    div()
        .id("pairing-hint")
        .role(Role::Status)
        .aria_label(said)
        .debug_selector(|| "pairing-hint".to_owned())
        .flex()
        .items_center()
        .gap(px(8.))
        .min_w_0()
        .font_family(SANS)
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_SIZE * 1.5))
        .text_color(theme.ink())
        .child(
            svg()
                .path(icon.path())
                .size(px(ICON))
                .flex_none()
                .text_color(theme.ink()),
        )
}

fn code_hint(
    name: &SharedString,
    code: PairingCode,
    theme: &Theme,
) -> saseon::Stateful<saseon::Div> {
    hint(
        IconName::Link,
        SharedString::from(format!("Enter {code} on {name} to pair.")),
        theme,
    )
    .child("Enter")
    .child(div().font_family(MONO).child(code.to_string()))
    .child(SharedString::from(format!("on {name}")))
}

/// The whole sentence, wrapped rather than cut, since what settles it comes last; the icon stays by its first line.
fn disagreeing_hint(said: SharedString, theme: &Theme) -> saseon::Stateful<saseon::Div> {
    hint(IconName::Warn, said.clone(), theme)
        .items_start()
        .child(div().flex_1().min_w_0().child(said))
}
