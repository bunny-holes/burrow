//! The draft's `Option` (`design/src/lib/components/Option.svelte`): an icon, a title and a switch on one line. It is
//! called `OptionRow` here because `Option` is Rust's.

use gpui::{
    App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, prelude::FluentBuilder as _, px, svg,
};

use crate::shared::assets::Icon;
use crate::shared::theme::{SANS, Theme};
use crate::shared::ui::toggle::Toggle;

const HEIGHT: f32 = 22.;
const ICON: f32 = 20.;
const TITLE_SIZE: f32 = 15.;
/// The draft's `leading-snug`, 1.375.
const TITLE_LINE_HEIGHT: f32 = TITLE_SIZE * 1.375;
/// The draft's `opacity-55` on a disabled option. Its switch dims on its own as well, so that one is under 0.4 of
/// this.
const DISABLED_OPACITY: f32 = 0.55;

/// A line with an icon, a title and the draft's Toggle at the right. The icon is ink while the switch is on and muted
/// while it is off. As the Toggle, it does nothing yet.
#[derive(IntoElement)]
pub(crate) struct OptionRow {
    icon: Icon,
    title: SharedString,
    checked: bool,
    disabled: bool,
}

impl OptionRow {
    /// The title is also the name of the switch.
    pub(crate) fn new(icon: Icon, title: impl Into<SharedString>) -> Self {
        Self {
            icon,
            title: title.into(),
            checked: false,
            disabled: false,
        }
    }

    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// The draft dims the whole line, and its switch with it.
    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for OptionRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let icon_color = if self.checked { theme.ink } else { theme.muted };
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(HEIGHT))
            .when(self.disabled, |row| row.opacity(DISABLED_OPACITY))
            .child(
                svg()
                    .path(self.icon.path())
                    .size(px(ICON))
                    .flex_none()
                    .text_color(icon_color),
            )
            .child(
                div()
                    .flex_1()
                    .font_family(SANS)
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(TITLE_LINE_HEIGHT))
                    .text_color(theme.ink)
                    .child(self.title.clone()),
            )
            .child(
                Toggle::new(self.title)
                    .checked(self.checked)
                    .disabled(self.disabled),
            )
    }
}
