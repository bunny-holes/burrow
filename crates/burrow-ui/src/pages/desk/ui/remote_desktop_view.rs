use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, px,
};
use saseon::Disableable as _;
use saseon::a11y::static_text;
use saseon::button::Button;
use saseon::label::Label;
use saseon::theme::{SANS, Theme};

/// Whether Remote Desktop to the chosen Windows computer is on, in words, and whether it can be turned on from here.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct RemoteDesktopState {
    pub(crate) heading: SharedString,
    pub(crate) help: SharedString,
    pub(crate) switch: Option<RemoteDesktopSwitch>,
}

/// The button for it, one for all it does, so the focus stays on it while that changes. There is none where neither can
/// be done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RemoteDesktopSwitch {
    Open,
    TurnOn,
    TurningOn,
}

/// Remote Desktop to the chosen computer, under the inspector.
#[derive(IntoElement)]
pub(crate) struct RemoteDesktopView<F: Fn(&ClickEvent, &mut Window, &mut App) + 'static> {
    pub(crate) state: RemoteDesktopState,
    pub(crate) press: F,
}

impl<F: Fn(&ClickEvent, &mut Window, &mut App) + 'static> RenderOnce for RemoteDesktopView<F> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let RemoteDesktopState {
            heading,
            help,
            switch,
        } = self.state;
        let press = self.press;
        div()
            .debug_selector(|| "remote-desktop".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .text_color(cx.global::<Theme>().ink())
            .child(static_text(
                "remote-desktop-heading",
                heading.clone(),
                Label::title(heading),
            ))
            .child(static_text(
                "remote-desktop-help",
                help.clone(),
                div().font_family(SANS).child(help),
            ))
            .children(switch.map(|switch| {
                let (label, waiting) = match switch {
                    RemoteDesktopSwitch::Open => ("Open Remote Desktop", false),
                    RemoteDesktopSwitch::TurnOn => ("Turn on Remote Desktop", false),
                    RemoteDesktopSwitch::TurningOn => ("Turning on\u{2026}", true),
                };
                Button::new("remote-desktop-button")
                    .label(label)
                    .disabled(waiting)
                    .on_click(press)
            }))
    }
}
