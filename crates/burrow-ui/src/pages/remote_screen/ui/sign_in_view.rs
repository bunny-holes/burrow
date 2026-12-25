use saseon::Disableable as _;
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::input::{Input, InputState};
use saseon::label::Label;
use saseon::theme::{DISPLAY, SANS, Theme};
use saseon::{
    App, ClickEvent, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled, Window, div, px,
};

use crate::shared::callback::Callback;
use crate::shared::theme::accent_text;

const WIDTH: f32 = 380.;
const HEADING_SIZE: f32 = 26.;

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
        let theme = *cx.global::<Theme>();
        let SignInState {
            heading,
            note,
            trouble,
            is_signing_in,
        } = self.state;
        let on_sign_in = self.actions.on_sign_in;
        let field = |id: &'static str, label: &'static str, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(Label::micro(label.to_uppercase()).text_color(theme.muted()))
                .child(
                    Input::new(input)
                        .id(id)
                        .accessibility_label(label)
                        .disabled(is_signing_in),
                )
        };
        let words = |id: &'static str, words: SharedString, colour: Hsla| {
            static_text(
                id,
                words.clone(),
                div()
                    .debug_selector(move || id.to_owned())
                    .font_family(SANS)
                    .text_size(px(14.))
                    .line_height(px(21.))
                    .text_color(colour)
                    .child(words),
            )
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.panel())
            .child(
                div()
                    .debug_selector(|| "remote-sign-in".to_owned())
                    .w(px(WIDTH))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .text_color(theme.ink())
                    .child(
                        div()
                            .id("remote-sign-in-heading")
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label(heading.clone())
                            .font_family(DISPLAY)
                            .text_size(px(HEADING_SIZE))
                            .line_height(px(HEADING_SIZE * 1.25))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(heading),
                    )
                    .child(words("remote-sign-in-note", note, theme.muted()))
                    .children(trouble.map(|trouble| {
                        words("remote-sign-in-trouble", trouble, accent_text(&theme))
                    }))
                    .child(field("remote-user", "User name", &self.user))
                    .child(field("remote-password", "Password", &self.password))
                    .child(
                        div().flex().justify_end().child(
                            Button::new("remote-sign-in-go")
                                .label(if is_signing_in {
                                    "Signing in\u{2026}"
                                } else {
                                    "Sign in"
                                })
                                .primary()
                                .disabled(is_signing_in)
                                .on_click(move |event, window, cx| on_sign_in(event, window, cx)),
                        ),
                    ),
            )
    }
}
