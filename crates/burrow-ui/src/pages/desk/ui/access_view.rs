use std::rc::Rc;

use burrow_domain::{InputPermission, InputStatus};
use gpui::{
    App, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    div, px,
};
use saseon::a11y::static_text;
use saseon::text::title;
use saseon::theme::{SANS, Theme};
use saseon::ui::button::Button;

/// A missing permission here has a button. On the other desk we can only give directions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AccessState {
    pub(crate) other: Option<SharedString>,
    pub(crate) status: InputStatus,
}

type OpenSettings = Rc<dyn Fn(&InputPermission, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub(crate) struct AccessView {
    pub(crate) state: AccessState,
    pub(crate) open: OpenSettings,
}

impl RenderOnce for AccessView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let AccessState { other, status } = self.state;
        let here = other.is_none();
        let who = other.as_deref().unwrap_or("This computer");
        let heading = format!("{who} can’t be controlled");
        let detail = match status {
            InputStatus::MissingAccessibility => "Accessibility",
            InputStatus::MissingInputMonitoring => "Input Monitoring",
            InputStatus::MissingBoth => "Accessibility and Input Monitoring",
            InputStatus::Unavailable => "Input could not start. Burrow will try again.",
            InputStatus::Checking => "Waiting for Burrow to report its permissions.",
            InputStatus::Allowed => return div(),
        };
        let detail = match status {
            InputStatus::Unavailable | InputStatus::Checking => detail.to_owned(),
            _ => {
                let where_to = if here {
                    "In".to_owned()
                } else {
                    format!("On {who}, in")
                };
                format!(
                    "{where_to} System Settings → Privacy & Security, turn on Burrow under {detail}."
                )
            }
        };
        let buttons = [
            (
                InputPermission::Accessibility,
                "open-accessibility",
                "Open Accessibility",
            ),
            (
                InputPermission::InputMonitoring,
                "open-input-monitoring",
                "Open Input Monitoring",
            ),
        ];
        div()
            .debug_selector(|| "input-access".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .text_color(cx.global::<Theme>().ink)
            .child(static_text(
                "access-heading",
                heading.clone(),
                title(heading),
            ))
            .child(static_text(
                "access-help",
                detail.clone(),
                div().font_family(SANS).child(detail),
            ))
            .children(buttons.into_iter().filter_map(|(permission, id, label)| {
                if !here || !status.missing(permission) {
                    return None;
                }
                let open = Rc::clone(&self.open);
                Some(
                    Button::new(id, label)
                        .on_click(move |_, window, cx| open(&permission, window, cx)),
                )
            }))
    }
}
