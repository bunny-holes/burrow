use std::rc::Rc;

use burrow_domain::{InputPermission, InputStatus};
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::label::Label;
use saseon::text::NO_VALUE;
use saseon::theme::{MONO, SANS, Theme};
use saseon::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled, Window,
    div, prelude::FluentBuilder, px,
};

use crate::shared::callback::Callback;

/// This computer's permissions to use its mouse and keyboard, as its system last told them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PermissionsState {
    /// None while sharing is stopped: nothing asks the system then.
    pub(crate) input: Option<InputStatus>,
}

pub(crate) type OpenSettings = Rc<dyn Fn(&InputPermission, &mut Window, &mut App)>;

/// Both permissions, what the system says of each and a button to its pane of System Settings, at all times: the user
/// checks or changes them whenever they want. While this computer can't be controlled, a heading says why above them,
/// and the button of a permission that is off is drawn in full. macOS gives Input Monitoring only to a Burrow that
/// starts after it was turned on, so while it is off, Burrow offers to start again.
#[derive(IntoElement)]
pub(crate) struct PermissionsView {
    pub(crate) state: PermissionsState,
    pub(crate) open: OpenSettings,
    pub(crate) start_again: Callback<ClickEvent>,
}

const HEADING: &str = "This computer can’t be controlled";
/// Shown short, under the permission it is about, and read in full.
const AFTER_A_START: &str = "Works after a restart.";
const AFTER_A_START_READ: &str = "macOS counts Input Monitoring once Burrow starts again.";

/// Each permission: what it is called, and the ids of its line and its button.
const PERMISSIONS: [(InputPermission, &str, &str, &str); 2] = [
    (
        InputPermission::Accessibility,
        "Accessibility",
        "accessibility-state",
        "open-accessibility",
    ),
    (
        InputPermission::InputMonitoring,
        "Input Monitoring",
        "input-monitoring-state",
        "open-input-monitoring",
    ),
];

/// What a row says of one permission.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Granted {
    On,
    Off,
    Checking,
    NotChecked,
}

impl Granted {
    fn of(input: Option<InputStatus>, permission: InputPermission) -> Self {
        match input {
            None => Self::NotChecked,
            Some(InputStatus::Checking) => Self::Checking,
            Some(status) if status.missing(permission) => Self::Off,
            Some(_) => Self::On,
        }
    }

    /// What the row shows, and how it reads to assistive technology.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::On => ("On", "on"),
            Self::Off => ("Off", "off"),
            Self::Checking => ("Checking…", "checking"),
            Self::NotChecked => (NO_VALUE, "not checked while sharing is stopped"),
        }
    }
}

impl RenderOnce for PermissionsView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let input = self.state.input;
        let start_again = self.start_again;
        let waits_for_a_start =
            input.is_some_and(|input| input.missing(InputPermission::InputMonitoring));
        div()
            .debug_selector(|| "permissions".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .text_color(theme.ink())
            .map(|view| match why_blocked(input) {
                Some(why) => view
                    .child(static_text(
                        "permissions-heading",
                        HEADING,
                        Label::title(HEADING),
                    ))
                    .child(static_text(
                        "permissions-help",
                        why.clone(),
                        div().font_family(SANS).child(why),
                    )),
                None => view.child(static_text(
                    "permissions-heading",
                    "Permissions on this computer",
                    Label::micro("PERMISSIONS ON THIS COMPUTER").text_color(theme.muted()),
                )),
            })
            .children(PERMISSIONS.map(|(permission, name, line_id, button_id)| {
                let granted = Granted::of(input, permission);
                let (shown, read) = granted.words();
                let open = Rc::clone(&self.open);
                let button = Button::new(button_id)
                    .label(format!("Open {name}"))
                    .on_click(move |_, window, cx| open(&permission, window, cx));
                let line = div()
                    .flex()
                    .justify_between()
                    .gap(px(8.))
                    .font_family(SANS)
                    .child(div().truncate().child(name))
                    .child(
                        div()
                            .flex_none()
                            .font_family(MONO)
                            .text_color(if granted == Granted::Off {
                                theme.ink()
                            } else {
                                theme.muted()
                            })
                            .child(shown),
                    );
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(static_text(line_id, format!("{name}: {read}"), line))
                    // A permission that is off keeps the full outlined button; one that is on only waits to be looked at.
                    .map(|row| {
                        if granted == Granted::Off {
                            row.child(button)
                        } else {
                            row.child(div().flex().child(button.ghost()))
                        }
                    })
            }))
            .when(waits_for_a_start, |view| {
                view.child(static_text(
                    "after-a-start",
                    AFTER_A_START_READ,
                    div()
                        .font_family(SANS)
                        .text_color(theme.muted())
                        .child(AFTER_A_START),
                ))
                .child(
                    div().flex().child(
                        Button::new("start-again")
                            .label("Restart Burrow")
                            .ghost()
                            .on_click(move |event, window, cx| start_again(event, window, cx)),
                    ),
                )
            })
    }
}

/// Why nobody can be in control here, or none when nothing stands in the way.
fn why_blocked(input: Option<InputStatus>) -> Option<String> {
    let under = match input? {
        InputStatus::Allowed | InputStatus::Checking => return None,
        InputStatus::Unavailable => {
            return Some("Input could not start. Burrow will try again.".to_owned());
        }
        InputStatus::MissingAccessibility => "Accessibility",
        InputStatus::MissingInputMonitoring => "Input Monitoring",
        InputStatus::MissingBoth => "Accessibility and Input Monitoring",
    };
    Some(format!(
        "In System Settings → Privacy & Security, turn on Burrow under {under}."
    ))
}
