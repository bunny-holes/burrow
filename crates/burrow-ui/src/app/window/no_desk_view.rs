//! What stands in the desk's place when it cannot be shown: why, and Close.

use saseon::button::{Button, ButtonVariants as _};
use saseon::empty::{Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle};
use saseon::space::Space;
use saseon::{
    App, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, ThemeStyled as _, Window, div,
};

use crate::shared::callback::Callback;

const TITLE: &str = "Burrow cannot show the desk";

#[derive(IntoElement)]
pub(crate) struct NoDeskView {
    why: SharedString,
    on_close: Callback<ClickEvent>,
}

impl NoDeskView {
    pub(crate) fn new(why: SharedString, on_close: Callback<ClickEvent>) -> Self {
        Self { why, on_close }
    }
}

impl RenderOnce for NoDeskView {
    fn render(self, _window: &mut Window, _: &mut App) -> impl IntoElement {
        let on_close = self.on_close;
        div()
            .debug_selector(|| "no-desk".to_owned())
            .size_full()
            .flex()
            .pad(Space::Margin)
            .child(
                Empty::new()
                    .header(
                        EmptyHeader::new()
                            .title(EmptyTitle::new().accessibility_label(TITLE).child(TITLE))
                            .description(
                                EmptyDescription::new()
                                    .accessibility_label(self.why.clone())
                                    .child(self.why),
                            ),
                    )
                    .content(
                        EmptyContent::new().child(
                            Button::new("no-desk-close")
                                .label("Close")
                                .primary()
                                .autofocus()
                                .on_click(move |event, window, cx| on_close(event, window, cx)),
                        ),
                    ),
            )
    }
}
