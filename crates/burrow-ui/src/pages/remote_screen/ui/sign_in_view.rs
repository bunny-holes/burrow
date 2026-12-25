use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::form::{field, v_form};
use saseon::input::{Input, InputState};
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::{Fill, Tone};
use saseon::{
    ActiveTheme as _, App, ClickEvent, Disableable as _, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, StyledExt as _,
    ThemeStyled as _, Window, div, px,
};

use crate::shared::callback::Callback;
use crate::shared::text::heading;

const WIDTH: f32 = 380.;

/// What is asked before there is a screen, and what became of the last try.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct SignInState {
    pub(crate) heading: SharedString,
    pub(crate) note: SharedString,
    pub(crate) trouble: Option<SharedString>,
    pub(crate) is_signing_in: bool,
}

pub(crate) struct SignInActions {
    pub(crate) on_sign_in: Callback<ClickEvent>,
}

/// Who signs in to the other computer, in the middle of the window where its screen will be.
#[derive(IntoElement)]
pub(crate) struct SignInView {
    pub(crate) state: SignInState,
    pub(crate) user: Entity<InputState>,
    pub(crate) password: Entity<InputState>,
    pub(crate) actions: SignInActions,
}

impl RenderOnce for SignInView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let SignInState {
            heading: title,
            note,
            trouble,
            is_signing_in,
        } = self.state;
        let on_sign_in = self.actions.on_sign_in;
        let asked = |id: &'static str, label: &'static str, input: &Entity<InputState>| {
            field().label(label).child(
                Input::new(input)
                    .id(id)
                    .accessibility_label(label)
                    .disabled(is_signing_in),
            )
        };
        let words = |id: &'static str, words: SharedString, tone: Tone| {
            static_text(
                id,
                words.clone(),
                div()
                    .debug_selector(move || id.to_owned())
                    .step(Step::Body)
                    .tone(tone, &theme)
                    .child(words),
            )
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .fill(Fill::Panel, &theme)
            .child(
                div()
                    .debug_selector(|| "remote-sign-in".to_owned())
                    .w(px(WIDTH))
                    .max_w_full()
                    .v_flex()
                    .gap_by(Space::Inset)
                    .child(heading("remote-sign-in-heading", 2, title, Step::Heading))
                    .child(words("remote-sign-in-note", note, Tone::Muted))
                    .children(
                        trouble
                            .map(|trouble| words("remote-sign-in-trouble", trouble, Tone::Error)),
                    )
                    .child(
                        v_form()
                            .id("remote-sign-in-fields")
                            .child(asked("remote-user", "User name", &self.user))
                            .child(asked("remote-password", "Password", &self.password))
                            .footer(
                                Button::new("remote-sign-in-go")
                                    .label(if is_signing_in {
                                        "Signing in\u{2026}"
                                    } else {
                                        "Sign in"
                                    })
                                    .primary()
                                    .disabled(is_signing_in)
                                    .on_click(move |event, window, cx| {
                                        on_sign_in(event, window, cx);
                                    }),
                            ),
                    ),
            )
    }
}
