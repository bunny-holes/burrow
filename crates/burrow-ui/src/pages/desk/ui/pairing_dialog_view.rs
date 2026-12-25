//! The draft's pairing dialog (`design/src/lib/components/PairingDialog.svelte`): a computer that placed this one asks
//! to be placed too, and its user types here the code that computer shows.

use crate::shared::callback::Callback;
use saseon::IconName;
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::checkbox::Checkbox;
use saseon::draw::{Cut, plate};
use saseon::input::{Input, InputState};
use saseon::theme::{DISPLAY, MONO, SANS, Theme};
use saseon::{
    App, BoxShadow, ClickEvent, Context, Entity, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, point, prelude::FluentBuilder, px, svg,
};

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PairingDialogState {
    /// The computer that asks, named as it named itself.
    pub(crate) name: SharedString,
    /// What is said of the wrong codes so far; none before the first.
    pub(crate) wrong: Option<SharedString>,
    /// When the desk holds another computer of the same name and system, whether the user said the one that asks
    /// replaces it; none when the desk holds none.
    pub(crate) replace: Option<bool>,
}

pub(crate) struct PairingDialogActions {
    /// The user checked replacing the computer of the same name, or cleared it: whether it is checked now.
    pub(crate) on_replace: Callback<bool>,
    pub(crate) on_decline: Callback<ClickEvent>,
}

/// The keys of the dialog, which take Tab and Shift-Tab before the window's root does, so the focus stays inside.
pub(crate) const DIALOG_KEYS: &str = "PairingDialog";

/// What the code shows before a digit is typed, and how a screen reader is told the code is written.
const PLACEHOLDER: &str = "000 000";
/// Digits alone, in two groups of three as the other computer shows them. What is typed or pasted otherwise is left out.
const DIGITS: &str = "999 999";

const WIDTH: f32 = 400.;
/// The corner the dialog has cut, as the ask dialog's.
const CUT: f32 = 18.;
/// The draft's 1px border, which the plate draws without taking room, so the box keeps this much for it.
const BORDER: f32 = 1.;
const SHADOW_DROP: f32 = 24.;
const SHADOW_BLUR: f32 = 48.;
const BODY_PADDING: f32 = 20.;
const BODY_GAP: f32 = 16.;
const ICON_BOX: f32 = 48.;
const ICON: f32 = 24.;
/// The draft's `pt-0.5` under the icon box's top.
const TEXT_TOP: f32 = 2.;
const TITLE_SIZE: f32 = 20.;
const TITLE_LINE_HEIGHT: f32 = 25.;
const LINE_TOP: f32 = 6.;
const LINE_SIZE: f32 = 14.;
const LINE_HEIGHT: f32 = 21.;
/// The code: the draft's `mt-4 h-12`, mono at 24px. The draft's 0.2em between the digits is not in saseon's field.
const CODE_TOP: f32 = 16.;
const CODE_HEIGHT: f32 = 48.;
const CODE_SIZE: f32 = 24.;
/// The wrong-code line: `mt-2 h-5`, kept while empty so a wrong code moves nothing.
const STATUS_TOP: f32 = 8.;
const STATUS_HEIGHT: f32 = 20.;
const STATUS_SIZE: f32 = 13.;
/// The offer to replace a computer of the same name: under the wrong-code line, its words above its button.
const REPLACE_TOP: f32 = 8.;
const REPLACE_GAP: f32 = 12.;
const FOOTER_PADDING: f32 = 12.;

/// The field a code is typed in, empty. Its digits are its own until all are there.
pub(crate) fn code_field(window: &mut Window, cx: &mut Context<InputState>) -> InputState {
    InputState::new(window, cx)
        .mask_pattern(DIGITS)
        .placeholder(PLACEHOLDER)
}

/// The dialog itself; the window puts it over a veil in its middle. It asks nothing of the core: what a whole code means
/// is the screen's to say.
#[derive(IntoElement)]
pub(crate) struct PairingDialogView {
    state: PairingDialogState,
    code: Entity<InputState>,
    actions: PairingDialogActions,
    dialog_focus: Option<FocusHandle>,
    decline_focus: Option<FocusHandle>,
}

impl PairingDialogView {
    /// `code` is a [`code_field`].
    pub(crate) fn new(
        state: PairingDialogState,
        code: &Entity<InputState>,
        actions: PairingDialogActions,
    ) -> Self {
        Self {
            state,
            code: code.clone(),
            actions,
            dialog_focus: None,
            decline_focus: None,
        }
    }

    /// The focus the dialog holds its controls in, and the focus the Decline button takes, so the keyboard reaches each;
    /// the code and the offer to replace, saseon's field and check box, keep their own.
    pub(crate) fn focus(mut self, dialog: &FocusHandle, decline: &FocusHandle) -> Self {
        self.dialog_focus = Some(dialog.clone());
        self.decline_focus = Some(decline.clone());
        self
    }
}

impl RenderOnce for PairingDialogView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let PairingDialogState {
            name,
            wrong,
            replace,
        } = self.state;
        let PairingDialogActions {
            on_replace,
            on_decline,
        } = self.actions;
        let title = SharedString::from(format!("{name} wants to share this keyboard and mouse"));
        let code = div()
            .debug_selector(|| "pairing-code".to_owned())
            .mt(px(CODE_TOP))
            .child(
                Input::new(&self.code)
                    .id("pairing-code")
                    .accessibility_label("Pairing code")
                    .h(px(CODE_HEIGHT))
                    .font_family(MONO)
                    .text_size(px(CODE_SIZE))
                    .line_height(px(CODE_SIZE * 1.25)),
            );
        // The draft's ghost `.cmd`, saseon's button.
        let mut decline = Button::new("pairing-decline")
            .label("Decline")
            .ghost()
            .icon(IconName::Close)
            .on_click(move |event, window, cx| on_decline(event, window, cx));
        if let Some(focus) = &self.decline_focus {
            decline = decline.track_focus(&focus.clone().tab_stop(true));
        }
        let offer = replace.map(|replacing| {
            let check = Checkbox::new("pairing-replace")
                .label("Replace the old one")
                .checked(replacing)
                .on_click(move |checked, window, cx| on_replace(checked, window, cx));
            replace_offer(&name, check, &theme)
        });
        let dialog = div().id("pairing");
        let dialog = match &self.dialog_focus {
            Some(focus) => dialog.track_focus(focus),
            None => dialog,
        };
        dialog
            .key_context(DIALOG_KEYS)
            .role(Role::Dialog)
            .aria_label(title.clone())
            .debug_selector(|| "pairing".to_owned())
            .relative()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .p(px(BORDER))
            .text_color(theme.ink())
            // The box shadow is a rectangle, so it ignores the cut corner that the draft's shadow follows.
            .shadow(vec![BoxShadow {
                color: theme.deep_shadow(),
                offset: point(px(0.), px(SHADOW_DROP)),
                blur_radius: px(SHADOW_BLUR),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(plate(
                Cut::bottom_right(CUT),
                Some(theme.panel()),
                Some(theme.ink()),
            ))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(BODY_GAP))
                    .p(px(BODY_PADDING))
                    .child(icon_box(&theme))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pt(px(TEXT_TOP))
                            .child(heading(title))
                            .child(line(&name, &theme))
                            .child(code)
                            .child(status(wrong))
                            .children(offer),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .p(px(FOOTER_PADDING))
                    .border_t_1()
                    .border_color(theme.hair())
                    .child(decline),
            )
    }
}

fn icon_box(theme: &Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "pairing-icon".to_owned())
        .size(px(ICON_BOX))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.accent())
        .child(
            svg()
                .path(IconName::Link.path())
                .size(px(ICON))
                .flex_none()
                .text_color(theme.onaccent()),
        )
}

fn heading(title: SharedString) -> impl IntoElement {
    div()
        .id("pairing-title")
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(title.clone())
        .debug_selector(|| "pairing-title".to_owned())
        .font_family(DISPLAY)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(px(TITLE_LINE_HEIGHT))
        .child(title)
}

/// What the user does: the line under the title.
fn line(name: &SharedString, theme: &Theme) -> impl IntoElement {
    let said = SharedString::from(format!("Type the code {name} shows."));
    let text = div()
        .debug_selector(|| "pairing-line".to_owned())
        .mt(px(LINE_TOP))
        .font_family(SANS)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(LINE_SIZE))
        .line_height(px(LINE_HEIGHT))
        .text_color(theme.muted())
        .child(said.clone());
    static_text("pairing-line", said, text)
}

/// Why the last code was not taken, read out as it changes. The line is kept while empty, so a wrong code moves nothing.
fn status(wrong: Option<SharedString>) -> impl IntoElement {
    div()
        .mt(px(STATUS_TOP))
        .h(px(STATUS_HEIGHT))
        .font_family(SANS)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(STATUS_SIZE))
        .line_height(px(STATUS_HEIGHT))
        .when_some(wrong, |line, wrong| {
            line.child(
                div()
                    .id("pairing-status")
                    .role(Role::Status)
                    .aria_label(wrong.clone())
                    .debug_selector(|| "pairing-status".to_owned())
                    .child(wrong),
            )
        })
}

/// A computer of the same name and system stands on the desk with another key: the same computer with a new key, or
/// another computer. Only the user can say which, so this says what replacing does and offers it; checked, the right
/// code replaces the old one.
fn replace_offer(name: &SharedString, check: Checkbox, theme: &Theme) -> impl IntoElement {
    let said = SharedString::from(format!(
        "This desk already has a {name} with another key. If it is this computer, replace the old one: \
         it leaves the desk and is trusted no more."
    ));
    let text = div()
        .debug_selector(|| "pairing-namesake".to_owned())
        .font_family(SANS)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(LINE_SIZE))
        .line_height(px(LINE_HEIGHT))
        .text_color(theme.muted())
        .child(said.clone());
    div()
        .mt(px(REPLACE_TOP))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(REPLACE_GAP))
        .child(static_text("pairing-namesake", said, text))
        .child(check)
}
