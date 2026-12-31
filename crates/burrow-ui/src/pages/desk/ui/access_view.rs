use burrow_domain::{InputPermission, InputStatus};
use saseon::{ActiveTheme as _, App, IntoElement, RenderOnce, SharedString, Window, div};

use super::told::told;

/// Another computer on the desk that can't be controlled. Only directions can be given from here: the buttons to its
/// settings are on its own desk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AccessState {
    pub(crate) computer: SharedString,
    pub(crate) status: InputStatus,
}

#[derive(IntoElement)]
pub(crate) struct AccessView {
    pub(crate) state: AccessState,
}

impl RenderOnce for AccessView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let AccessState { computer, status } = self.state;
        let under = match status {
            InputStatus::MissingAccessibility => "Accessibility",
            InputStatus::MissingInputMonitoring => "Input Monitoring",
            InputStatus::MissingBoth => "Accessibility and Input Monitoring",
            InputStatus::Unavailable => {
                "Input is unavailable. Check that Burrow is running in the active session."
            }
            InputStatus::Checking => "Waiting for Burrow to report its permissions.",
            InputStatus::Allowed => return div(),
        };
        let detail = if status.missing(InputPermission::Accessibility)
            || status.missing(InputPermission::InputMonitoring)
        {
            format!(
                "On {computer}, in System Settings → Privacy & Security, turn on Burrow under {under}."
            )
        } else {
            under.to_owned()
        };
        told(
            "input-access",
            ("access-heading", format!("{computer} can’t be controlled")),
            ("access-help", detail),
            cx.theme(),
        )
    }
}
