use burrow_domain::PairingCode;
use saseon::component::Size;
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::{Theme, Tone};
use saseon::{
    ActiveTheme as _, App, Div, Icon, IconName, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, Sizable as _, Stateful,
    StatefulInteractiveElement as _, Styled as _, ThemeStyled as _, Window, div,
    prelude::FluentBuilder as _, px,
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

/// The line under the board, kept while empty so nothing moves when it fills. A sentence of desks that disagree may
/// wrap, and the line grows with it.
const HEIGHT: f32 = 28.;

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
        let theme = *cx.theme();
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
fn hint(icon: IconName, said: SharedString, theme: &Theme) -> Stateful<Div> {
    div()
        .id("pairing-hint")
        .role(Role::Status)
        .aria_label(said)
        .debug_selector(|| "pairing-hint".to_owned())
        .flex()
        .items_center()
        .gap_by(Space::Near)
        .min_w_0()
        .step(Step::Strong)
        .tone(Tone::Ink, theme)
        .child(
            Icon::new(icon)
                .with_size(Size::Small)
                .tone(Tone::Ink, theme),
        )
}

fn code_hint(name: &SharedString, code: PairingCode, theme: &Theme) -> Stateful<Div> {
    hint(
        IconName::Link,
        SharedString::from(format!("Enter {code} on {name} to pair.")),
        theme,
    )
    .child("Enter")
    .child(div().step(Step::Mono).child(code.to_string()))
    .child(SharedString::from(format!("on {name}")))
}

/// The whole sentence, wrapped rather than cut, since what settles it comes last; the icon stays by its first line.
fn disagreeing_hint(said: SharedString, theme: &Theme) -> Stateful<Div> {
    hint(IconName::Warn, said.clone(), theme)
        .items_start()
        .child(div().flex_1().min_w_0().child(said))
}
