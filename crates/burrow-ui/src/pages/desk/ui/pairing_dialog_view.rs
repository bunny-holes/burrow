//! The draft's pairing dialog (`design/src/lib/components/PairingDialog.svelte`): a computer that placed this one asks
//! to be placed too, and its user types here the code that computer shows.

use gpui::{
    App, BoxShadow, ClickEvent, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement,
    Styled, Window, div, point, prelude::FluentBuilder, px, svg,
};
use saseon::a11y::static_text;
use saseon::assets::Icon;
use saseon::callback::Callback;
use saseon::draw::{Cut, focus_ring, focus_visible, plate};
use saseon::text::spaced_line;
use saseon::theme::{DISPLAY, MONO, SANS, Theme};
use saseon::ui::button::{Button, ButtonRole};

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PairingDialogState {
    /// The computer that asks, named as it named itself.
    pub(crate) name: SharedString,
    /// The digits typed so far: at most five, since the sixth sends the code.
    pub(crate) typed: SharedString,
    /// What is said of the wrong codes so far; none before the first.
    pub(crate) wrong: Option<SharedString>,
    /// When the desk holds another computer of the same name and system, whether the user said the one that asks
    /// replaces it; none when the desk holds none.
    pub(crate) replace: Option<bool>,
}

#[expect(
    clippy::struct_field_names,
    reason = "every View's callbacks are named `on_…`, as the others' are"
)]
pub(crate) struct PairingDialogActions {
    /// A key went down in the code.
    pub(crate) on_key: Callback<KeyDownEvent>,
    /// The user checked or cleared replacing the computer of the same name.
    pub(crate) on_replace: Callback<ClickEvent>,
    pub(crate) on_decline: Callback<ClickEvent>,
}

/// What the code shows before a digit is typed, and how a screen reader is told the code is written.
const PLACEHOLDER: &str = "000 000";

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
/// The code: the draft's `mt-4 h-12 px-3`, mono at 24px with 0.2em between the digits.
const CODE_TOP: f32 = 16.;
const CODE_HEIGHT: f32 = 48.;
const CODE_PADDING: f32 = 12.;
const CODE_SIZE: f32 = 24.;
const CODE_SPACING: f32 = 0.2;
const CARET_WIDTH: f32 = 1.5;
/// The wrong-code line: `mt-2 h-5`, kept while empty so a wrong code moves nothing.
const STATUS_TOP: f32 = 8.;
const STATUS_HEIGHT: f32 = 20.;
const STATUS_SIZE: f32 = 13.;
/// The offer to replace a computer of the same name: under the wrong-code line, its words above its button.
const REPLACE_TOP: f32 = 8.;
const REPLACE_GAP: f32 = 12.;
const FOOTER_PADDING: f32 = 12.;
/// The draft's `.cmd`: 36px high, 16px at the sides and a 1px border, 14px text, an icon of 16px.
const COMMAND_HEIGHT: f32 = 36.;
const COMMAND_PADDING: f32 = 16.;
const COMMAND_GAP: f32 = 8.;
const COMMAND_TEXT: f32 = 14.;
const COMMAND_ICON: f32 = 16.;

/// The dialog itself; the window puts it over a veil in its middle. It asks nothing of the core: what a key means is
/// the screen's to say.
#[derive(IntoElement)]
pub(crate) struct PairingDialogView {
    state: PairingDialogState,
    actions: PairingDialogActions,
    code_focus: Option<FocusHandle>,
    replace_focus: Option<FocusHandle>,
    decline_focus: Option<FocusHandle>,
}

impl PairingDialogView {
    pub(crate) fn new(state: PairingDialogState, actions: PairingDialogActions) -> Self {
        Self {
            state,
            actions,
            code_focus: None,
            replace_focus: None,
            decline_focus: None,
        }
    }

    /// The focus the code, the offer to replace and the Decline button take, so the keyboard reaches each.
    pub(crate) fn focus(
        mut self,
        code: &FocusHandle,
        replace: &FocusHandle,
        decline: &FocusHandle,
    ) -> Self {
        self.code_focus = Some(code.clone());
        self.replace_focus = Some(replace.clone());
        self.decline_focus = Some(decline.clone());
        self
    }
}

impl RenderOnce for PairingDialogView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let PairingDialogState {
            name,
            typed,
            wrong,
            replace,
        } = self.state;
        let PairingDialogActions {
            on_key,
            on_replace,
            on_decline,
        } = self.actions;
        let title = SharedString::from(format!("{name} wants to share this keyboard and mouse"));
        let code_focused = self
            .code_focus
            .as_ref()
            .is_some_and(|focus| focus.is_focused(window));
        let mut code =
            code_field(typed, code_focused, theme).on_key_down(move |event, window, cx| {
                on_key(event, window, cx);
            });
        if let Some(focus) = &self.code_focus {
            code = code.track_focus(&focus.clone().tab_stop(true));
        }
        let decline_ring = self
            .decline_focus
            .as_ref()
            .is_some_and(|focus| focus_visible(focus, window));
        let mut decline = decline_button(decline_ring, theme)
            .on_click(move |event, window, cx| on_decline(event, window, cx));
        if let Some(focus) = &self.decline_focus {
            decline = decline.track_focus(&focus.clone().tab_stop(true));
        }
        let offer = replace.map(|replacing| {
            let mut button = Button::new("pairing-replace", "Replace the old one")
                .role(ButtonRole::Check)
                .selected(replacing)
                .icon(Icon::Trash)
                .on_click(move |event, window, cx| on_replace(event, window, cx));
            if let Some(focus) = &self.replace_focus {
                button = button.track_focus(focus);
            }
            replace_offer(&name, button, theme)
        });
        div()
            .id("pairing")
            .role(Role::Dialog)
            .aria_label(title.clone())
            .debug_selector(|| "pairing".to_owned())
            .relative()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .p(px(BORDER))
            .text_color(theme.ink)
            // The box shadow is a rectangle, so it ignores the cut corner that the draft's shadow follows.
            .shadow(vec![BoxShadow {
                color: theme.deep_shadow,
                offset: point(px(0.), px(SHADOW_DROP)),
                blur_radius: px(SHADOW_BLUR),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(plate(
                Cut::bottom_right(CUT),
                Some(theme.panel),
                Some(theme.ink),
            ))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(BODY_GAP))
                    .p(px(BODY_PADDING))
                    .child(icon_box(theme))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pt(px(TEXT_TOP))
                            .child(heading(title))
                            .child(line(&name, theme))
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
                    .border_color(theme.hair)
                    .child(decline),
            )
    }
}

fn icon_box(theme: Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "pairing-icon".to_owned())
        .size(px(ICON_BOX))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.accent)
        .child(
            svg()
                .path(Icon::Link.path())
                .size(px(ICON))
                .flex_none()
                .text_color(theme.onaccent),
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
fn line(name: &SharedString, theme: Theme) -> impl IntoElement {
    let said = SharedString::from(format!("Type the code {name} shows."));
    let text = div()
        .debug_selector(|| "pairing-line".to_owned())
        .mt(px(LINE_TOP))
        .font_family(SANS)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(LINE_SIZE))
        .line_height(px(LINE_HEIGHT))
        .text_color(theme.muted)
        .child(said.clone());
    static_text("pairing-line", said, text)
}

/// The digits in two groups of three, as the other computer shows them.
fn grouped(typed: &str) -> String {
    if typed.len() > 3 {
        format!("{} {}", &typed[..3], &typed[3..])
    } else {
        typed.to_owned()
    }
}

/// The code the user types: a field of the draft's look that takes digits from the keyboard. While it has the focus a
/// caret stands where the next digit goes, and so does the ring, as a text field shows its focus however it came.
fn code_field(typed: SharedString, focused: bool, theme: Theme) -> gpui::Stateful<gpui::Div> {
    let empty = typed.is_empty();
    let (shown, color) = if empty {
        (SharedString::from(PLACEHOLDER), theme.muted)
    } else {
        (SharedString::from(grouped(&typed)), theme.ink)
    };
    let text = spaced_line(shown, CODE_SPACING);
    let caret = focused.then(|| {
        div()
            .w(px(CARET_WIDTH))
            .h(px(CODE_SIZE * 1.25))
            .flex_none()
            .bg(theme.ink)
    });
    div()
        .id("pairing-code")
        .role(Role::TextInput)
        .aria_label("Pairing code")
        .aria_value(typed)
        .aria_placeholder(PLACEHOLDER)
        .debug_selector(|| "pairing-code".to_owned())
        .relative()
        .mt(px(CODE_TOP))
        .h(px(CODE_HEIGHT))
        .w_full()
        .flex()
        .items_center()
        .px(px(CODE_PADDING))
        .border_1()
        .border_color(theme.ink)
        .bg(theme.panel)
        .cursor_text()
        .font_family(MONO)
        .text_size(px(CODE_SIZE))
        .line_height(px(CODE_SIZE * 1.25))
        .text_color(color)
        // Before a digit the caret stands at the start, in front of the placeholder; after one, behind the digits.
        .map(|field| {
            if empty {
                field.children(caret).child(text)
            } else {
                field.child(text).children(caret)
            }
        })
        .when(focused, |field| {
            // The ring stands off the border box, and an absolute child is placed from inside the border.
            field.child(
                div()
                    .absolute()
                    .top(px(-1.))
                    .left(px(-1.))
                    .right(px(-1.))
                    .bottom(px(-1.))
                    .child(focus_ring(Cut::default(), theme.accent)),
            )
        })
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
fn replace_offer(name: &SharedString, button: Button, theme: Theme) -> impl IntoElement {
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
        .text_color(theme.muted)
        .child(said.clone());
    div()
        .mt(px(REPLACE_TOP))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(REPLACE_GAP))
        .child(static_text("pairing-namesake", said, text))
        .child(button)
}

/// The draft's ghost `.cmd`: its text and icon, and a border in the text's colour under the pointer.
fn decline_button(ring: bool, theme: Theme) -> gpui::Stateful<gpui::Div> {
    let ink = theme.ink;
    div()
        .id("pairing-decline")
        .role(Role::Button)
        .aria_label("Decline")
        .debug_selector(|| "pairing-decline".to_owned())
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(COMMAND_GAP))
        .h(px(COMMAND_HEIGHT))
        .px(px(COMMAND_PADDING))
        // The border takes its room unseen until the pointer is on the button.
        .border_1()
        .hover(move |style| style.border_color(ink))
        .cursor_pointer()
        .whitespace_nowrap()
        .font_family(SANS)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(COMMAND_TEXT))
        .line_height(px(COMMAND_TEXT))
        .text_color(ink)
        .child(
            svg()
                .path(Icon::Close.path())
                .size(px(COMMAND_ICON))
                .flex_none()
                .text_color(ink),
        )
        .child("Decline")
        .when(ring, |button| {
            // The ring stands off the border box, and an absolute child is placed from inside the border.
            button.child(
                div()
                    .absolute()
                    .top(px(-1.))
                    .left(px(-1.))
                    .right(px(-1.))
                    .bottom(px(-1.))
                    .child(focus_ring(Cut::default(), theme.accent)),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digits_stand_in_two_groups_of_three() {
        for (typed, shown) in [
            ("", ""),
            ("4", "4"),
            ("482", "482"),
            ("4829", "482 9"),
            ("48291", "482 91"),
        ] {
            assert_eq!(grouped(typed), shown, "{typed:?}");
        }
    }
}
