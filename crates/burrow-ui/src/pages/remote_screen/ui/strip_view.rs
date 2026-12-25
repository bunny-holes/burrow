use burrow_domain::Os;
use saseon::a11y::static_text;
use saseon::button::{Button, Toggle, ToggleGroup};
use saseon::component::Size;
use saseon::theme::{DISPLAY, MONO, Theme};
use saseon::{
    App, ClickEvent, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled, Window, div, px, svg,
};
use saseon::{Disableable as _, Sizable as _, TitleBar};

use crate::entities::computer::os_icon;
use crate::shared::callback::Callback;
use crate::shared::theme::accent_text;

const ICON_SIZE: f32 = 16.;
const NAME_SIZE: f32 = 17.;
const WAY_SIZE: f32 = 12.;

/// What Close says of itself: the window ends, and nothing there does.
const CLOSE: &str = "Close · its programs keep running";

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct StripState {
    pub(crate) name: SharedString,
    pub(crate) os: Os,
    /// How it is reached: nearby and how far, or not at all.
    pub(crate) way: SharedString,
    pub(crate) is_reachable: bool,
    /// There is a screen: its size can be chosen and keys sent to it.
    pub(crate) is_shown: bool,
}

pub(crate) struct StripActions {
    pub(crate) close: Callback<ClickEvent>,
    /// Whether the whole screen is to be fitted into the window.
    pub(crate) set_fit: Callback<bool>,
    pub(crate) send_ctrl_alt_del: Callback<ClickEvent>,
}

/// The window's title strip, which holds everything of Burrow's: nothing lies over the other screen.
#[derive(IntoElement)]
pub(crate) struct StripView {
    pub(crate) state: StripState,
    pub(crate) fit: bool,
    /// Ctrl+Alt+Del was sent a moment ago.
    pub(crate) sent: bool,
    /// Where the keyboard goes when it leaves the screen.
    pub(crate) focus: Option<FocusHandle>,
    pub(crate) actions: StripActions,
}

impl RenderOnce for StripView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let StripState {
            name,
            os,
            way,
            is_reachable,
            is_shown,
        } = self.state;
        let StripActions {
            close,
            set_fit,
            send_ctrl_alt_del,
        } = self.actions;
        let mut keys = Button::new("remote-ctrl-alt-del")
            .label(if self.sent { "Sent" } else { "Ctrl+Alt+Del" })
            .tooltip("Send Ctrl+Alt+Del")
            .outline()
            .with_size(Size::Small)
            .disabled(!is_shown)
            .on_click(move |event, window, cx| send_ctrl_alt_del(event, window, cx));
        if let Some(focus) = &self.focus {
            keys = keys.track_focus(&focus.clone().tab_stop(true));
        }
        TitleBar::new()
            .labels(CLOSE, "Minimize", "Zoom", "Restore")
            .on_close_window(close)
            .child(
                div()
                    .id("remote-name")
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label(name.clone())
                    .debug_selector(|| "remote-name".to_owned())
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .text_color(theme.ink())
                    .child(
                        svg()
                            .path(os_icon(os).path())
                            .size(px(ICON_SIZE))
                            .flex_none()
                            .text_color(theme.ink()),
                    )
                    .child(
                        div()
                            .font_family(DISPLAY)
                            .text_size(px(NAME_SIZE))
                            .line_height(px(NAME_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    ),
            )
            .child(static_text(
                "remote-way",
                way.clone(),
                div()
                    .debug_selector(|| "remote-way".to_owned())
                    .min_w_0()
                    .truncate()
                    .font_family(MONO)
                    .text_size(px(WAY_SIZE))
                    .text_color(if is_reachable {
                        theme.muted()
                    } else {
                        accent_text(&theme)
                    })
                    .child(way),
            ))
            .child(
                div()
                    .ml_auto()
                    // A press on these is theirs, not one that moves the window.
                    .occlude()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        ToggleGroup::new("remote-size")
                            .segmented()
                            .single()
                            .accessibility_label("Size of the screen")
                            .with_size(Size::Small)
                            .disabled(!is_shown)
                            .child(
                                Toggle::new("remote-fit")
                                    .label("Fit")
                                    .accessibility_label("Fit the window")
                                    .tooltip("Fit the window")
                                    .checked(self.fit),
                            )
                            .child(
                                Toggle::new("remote-actual")
                                    .label("1:1")
                                    .accessibility_label("Actual size")
                                    .tooltip("Actual size")
                                    .checked(!self.fit),
                            )
                            .on_click(move |cells: &Vec<bool>, window, cx| {
                                set_fit(&cells.first().copied().unwrap_or(true), window, cx);
                            }),
                    )
                    .child(keys),
            )
    }
}
