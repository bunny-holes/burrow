//! What stands in the pairing dialog: a computer that placed this one asks to be placed too, and its user types here the
//! code that computer shows.

use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::checkbox::Checkbox;
use saseon::dialog::Dialog;
use saseon::input::{Input, InputState};
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::Tone;
use saseon::{
    ActiveTheme as _, App, Context, Entity, IconName, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledExt as _, ThemeStyled as _, Window, WindowExt as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::shared::callback::Callback;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PairingState {
    /// The computer that asks, named as it named itself.
    pub(crate) name: SharedString,
    /// What is said of the wrong codes so far; none before the first.
    pub(crate) wrong: Option<SharedString>,
    /// When the desk holds another computer of the same name and system, whether the user said the one that asks
    /// replaces it; none when the desk holds none.
    pub(crate) replace: Option<bool>,
}

/// What the code shows before a digit is typed, and how a screen reader is told the code is written.
const PLACEHOLDER: &str = "000 000";
/// Digits alone, in two groups of three as the other computer shows them. What is typed or pasted otherwise is left out.
const DIGITS: &str = "999 999";

const WIDTH: f32 = 400.;
/// The line that says why the last code was not taken keeps its room while it is empty, so a wrong code moves nothing.
const STATUS_HEIGHT: f32 = 16.;

/// The field a code is typed in, empty. Its digits are its own until all are there.
pub(crate) fn code_field(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    InputState::new(window, cx)
        .mask_pattern(DIGITS)
        .placeholder(PLACEHOLDER)
}

/// The dialog that asks for the code `name` shows, with `body` in it. It is an answer that is asked for, so it goes by
/// Decline or Escape alone.
pub(crate) fn pairing_dialog_of(
    dialog: Dialog,
    name: &str,
    body: impl IntoElement,
    decline: impl Fn(&mut Window, &mut App) + Clone + 'static,
) -> Dialog {
    let escaped = decline.clone();
    dialog
        .id("pairing-dialog")
        .title(SharedString::from(format!(
            "{name} wants to share this keyboard and mouse"
        )))
        .width(WIDTH)
        .close_button(false)
        .overlay_closable(false)
        // The sixth digit sends the code; Return has nothing to send before it.
        .on_ok(|_, _, _| false)
        .on_cancel(move |_, window, cx| {
            escaped(window, cx);
            true
        })
        .child(body)
        .action(
            Button::new("pairing-decline")
                .label("Decline")
                .ghost()
                .icon(IconName::Close)
                .on_click(move |_, window, cx| {
                    decline(window, cx);
                    window.close_dialog(cx);
                }),
        )
}

/// It asks nothing of the core: what a whole code means is the screen's to say.
#[derive(IntoElement)]
pub(crate) struct PairingView {
    pub(crate) state: PairingState,
    /// A [`code_field`].
    pub(crate) code: Entity<InputState>,
    /// The user checked replacing the computer of the same name, or cleared it: whether it is checked now.
    pub(crate) on_replace: Callback<bool>,
}

impl RenderOnce for PairingView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let PairingState {
            name,
            wrong,
            replace,
        } = self.state;
        let on_replace = self.on_replace;
        let how = SharedString::from(format!("Type the code {name} shows."));
        div()
            .debug_selector(|| "pairing".to_owned())
            .v_flex()
            .gap_by(Space::Near)
            .step(Step::Body)
            .child(static_text(
                "pairing-line",
                how.clone(),
                div().tone(Tone::Muted, &theme).child(how),
            ))
            .child(
                Input::new(&self.code)
                    .id("pairing-code")
                    .accessibility_label("Pairing code"),
            )
            // Read out as it changes.
            .child(
                div()
                    .h(px(STATUS_HEIGHT))
                    .step(Step::Small)
                    .tone(Tone::Error, &theme)
                    .when_some(wrong, |line, wrong| {
                        line.child(
                            div()
                                .id("pairing-status")
                                .role(Role::Status)
                                .aria_label(wrong.clone())
                                .debug_selector(|| "pairing-status".to_owned())
                                .child(wrong),
                        )
                    }),
            )
            .children(replace.map(|replacing| {
                let said = namesake(&name);
                div()
                    .v_flex()
                    .items_start()
                    .gap_by(Space::Gap)
                    .child(static_text(
                        "pairing-namesake",
                        said.clone(),
                        div()
                            .debug_selector(|| "pairing-namesake".to_owned())
                            .tone(Tone::Muted, &theme)
                            .child(said),
                    ))
                    .child(
                        Checkbox::new("pairing-replace")
                            .label("Replace the old one")
                            .checked(replacing)
                            .on_click(move |checked, window, cx| on_replace(checked, window, cx)),
                    )
            }))
    }
}

/// A computer of the same name and system stands on the desk with another key: the same computer with a new key, or
/// another computer. Only the user can say which, so this says what replacing does; checked, the right code replaces the
/// old one.
fn namesake(name: &str) -> SharedString {
    format!(
        "This desk already has a {name} with another key. If it is this computer, replace the old one: it leaves the \
         desk and is trusted no more."
    )
    .into()
}
