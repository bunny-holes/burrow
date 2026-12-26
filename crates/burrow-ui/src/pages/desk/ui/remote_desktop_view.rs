use std::rc::Rc;

use burrow_domain::ComputerId;
use saseon::button::Button;
use saseon::component::Size;
use saseon::group_box::GroupBox;
use saseon::list::ListItem;
use saseon::{
    ActiveTheme as _, App, ClickEvent, Disableable as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Sizable as _, Styled as _, Window, div,
};

use super::told::told;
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
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Open => "Open Remote Desktop",
            Self::TurnOn => "Turn on Remote Desktop",
            Self::TurningOn => TURNING_ON,
        }
    }

    /// What the button beside a computer's name says.
    fn short_label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::TurnOn => "Turn on\u{2026}",
            Self::TurningOn => TURNING_ON,
        }
    }

    pub(super) fn beside(self, id: impl Into<saseon::ElementId>, name: &str) -> Button {
        Button::new(id)
            .label(self.short_label())
            .accessibility_label(self.says(name))
            .with_size(Size::Small)
            .disabled(self == Self::TurningOn)
    }

    /// What it does, for a button that is read out alone.
    pub(super) fn says(self, name: &str) -> SharedString {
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
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let press = Rc::new(self.press);
        let title = "Remote Desktop";
        let offers = self.offers.into_iter().enumerate().map(|(index, offer)| {
            let RemoteDesktopOffer {
                computer,
                name,
                switch,
            } = offer;
            let press = Rc::clone(&press);
            ListItem::new(("remote-desktop-computer", index))
                .title(name.clone())
                .action(
                    switch
                        .beside(("remote-desktop-offer", index), &name)
                        .on_click(move |_, window, cx| press(&computer, window, cx)),
                )
        });
        GroupBox::new()
            .id("remote-desktops")
            .title(title)
            .accessibility_label(title)
            .flex_none()
            .child(div().children(offers))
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
        told(
            "remote-desktop",
            ("remote-desktop-heading", heading),
            ("remote-desktop-help", help),
            cx.theme(),
        )
        .children(switch.map(|switch| {
            Button::new("remote-desktop-button")
                .label(switch.label())
                .disabled(switch == RemoteDesktopSwitch::TurningOn)
                .on_click(press)
        }))
    }
}
