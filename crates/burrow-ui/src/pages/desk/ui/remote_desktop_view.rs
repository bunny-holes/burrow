use std::rc::Rc;

use burrow_domain::ComputerId;
use saseon::Disableable as _;
use saseon::a11y::static_text;
use saseon::button::Button;
use saseon::label::Label;
use saseon::theme::{DISPLAY, SANS, Theme};
use saseon::{
    App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, px,
};

use crate::shared::callback::Callback;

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

impl RemoteDesktopSwitch {
    /// What the button beside a computer's name says.
    fn short_label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::TurnOn => "Turn on\u{2026}",
            Self::TurningOn => TURNING_ON,
        }
    }

    /// What it does, for a button that is read out alone.
    fn says(self, name: &str) -> SharedString {
        match self {
            Self::Open => format!("Open Remote Desktop to {name}").into(),
            Self::TurnOn => format!("Turn on Remote Desktop to {name}").into(),
            Self::TurningOn => format!("Turning on Remote Desktop to {name}").into(),
        }
    }
}

const TURNING_ON: &str = "Turning on\u{2026}";

/// A Windows computer of the desk whose Remote Desktop can be opened or turned on from here now.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct RemoteDesktopOffer {
    pub(crate) computer: ComputerId,
    pub(crate) name: SharedString,
    pub(crate) switch: RemoteDesktopSwitch,
}

/// Every such computer with its button, whichever card is chosen: the desk opens with this computer chosen, so what is
/// said of a chosen one alone would not tell anybody that a screen can be opened.
#[derive(IntoElement)]
pub(crate) struct RemoteDesktopOffersView {
    pub(crate) offers: Vec<RemoteDesktopOffer>,
    pub(crate) press: Callback<ComputerId>,
}

impl RenderOnce for RemoteDesktopOffersView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let press = Rc::new(self.press);
        let title = "Remote Desktop";
        div()
            .debug_selector(|| "remote-desktops".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .text_color(theme.ink())
            .child(static_text(
                "remote-desktops-title",
                title,
                Label::micro(title.to_uppercase()),
            ))
            .children(self.offers.into_iter().enumerate().map(|(index, offer)| {
                let RemoteDesktopOffer {
                    computer,
                    name,
                    switch,
                } = offer;
                let press = Rc::clone(&press);
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(DISPLAY)
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .child(
                        Button::new(("remote-desktop-offer", index))
                            .label(switch.short_label())
                            .accessibility_label(switch.says(&name))
                            .disabled(switch == RemoteDesktopSwitch::TurningOn)
                            .on_click(move |_, window, cx| press(&computer, window, cx)),
                    )
            }))
    }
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
                    RemoteDesktopSwitch::TurningOn => (TURNING_ON, true),
                };
                Button::new("remote-desktop-button")
                    .label(label)
                    .disabled(waiting)
                    .on_click(press)
            }))
    }
}
