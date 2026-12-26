use std::rc::Rc;

use burrow_domain::{InputPermission, InputStatus};
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants};
use saseon::component::Size;
use saseon::group_box::GroupBox;
use saseon::list::ListItem;
use saseon::space::Space;
use saseon::text::{NO_VALUE, Step};
use saseon::theme::Tone;
use saseon::{
    ActiveTheme as _, App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Sizable as _, Styled as _, StyledExt as _, ThemeStyled as _, Window, div,
    prelude::FluentBuilder as _,
};

use super::told::told;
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

const TITLE: &str = "Permissions on this computer";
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
        let theme = *cx.theme();
        let input = self.state.input;
        let start_again = self.start_again;
        let waits_for_a_start =
            input.is_some_and(|input| input.missing(InputPermission::InputMonitoring));
        let rows = PERMISSIONS.map(|(permission, name, line_id, button_id)| {
            let granted = Granted::of(input, permission);
            let (shown, read) = granted.words();
            let open = Rc::clone(&self.open);
            let button = Button::new(button_id)
                .label("Open")
                .accessibility_label(format!("Open {name}"))
                .with_size(Size::Small)
                .on_click(move |_, window, cx| open(&permission, window, cx))
                // A permission that is off keeps the full outlined button; one that is on only waits to be looked at.
                .when(granted != Granted::Off, ButtonVariants::ghost);
            ListItem::new(line_id)
                .title(name)
                .meta(shown)
                .accessibility_label(format!("{name}: {read}"))
                .action(button)
        });
        div()
            .debug_selector(|| "permissions".into())
            .v_flex()
            .flex_none()
            .gap_by(Space::Near)
            .children(why_blocked(input).map(|why| {
                told(
                    "permissions-blocked",
                    ("permissions-heading", HEADING),
                    ("permissions-help", why),
                    &theme,
                )
            }))
            .child(
                GroupBox::new()
                    .id("permission-rows")
                    .title(TITLE)
                    .accessibility_label(TITLE)
                    .child(div().children(rows)),
            )
            .when(waits_for_a_start, |view| {
                view.child(static_text(
                    "after-a-start",
                    AFTER_A_START_READ,
                    div()
                        .step(Step::Small)
                        .tone(Tone::Muted, &theme)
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
