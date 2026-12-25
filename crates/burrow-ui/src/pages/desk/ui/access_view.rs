use burrow_domain::{InputPermission, InputStatus};
use saseon::a11y::static_text;
use saseon::label::Label;
use saseon::theme::{SANS, Theme};
use saseon::{
    App, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    div, px,
};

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
        let heading = format!("{computer} can’t be controlled");
        let under = match status {
            InputStatus::MissingAccessibility => "Accessibility",
            InputStatus::MissingInputMonitoring => "Input Monitoring",
            InputStatus::MissingBoth => "Accessibility and Input Monitoring",
            InputStatus::Unavailable => "Input could not start. Burrow will try again.",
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
        div()
            .debug_selector(|| "input-access".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .text_color(cx.global::<Theme>().ink())
            .child(static_text(
                "access-heading",
                heading.clone(),
                Label::title(heading),
            ))
            .child(static_text(
                "access-help",
                detail.clone(),
                div().font_family(SANS).child(detail),
            ))
    }
}
