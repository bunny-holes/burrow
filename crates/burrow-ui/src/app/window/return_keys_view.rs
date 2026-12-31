//! The way home stays on the sending screen for the whole crossing.

use saseon::ActiveTheme as _;
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::Fill;
use saseon::window_border::WINDOW_CUT;
use saseon::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Role, Size,
    StatefulInteractiveElement as _, Styled as _, ThemeStyled as _, Window, div, px, size,
};

use crate::shared::text::heading;

pub(crate) const RETURN_SIZE: Size<Pixels> = size(px(440.), px(80.));

#[derive(IntoElement)]
pub(crate) struct ReturnKeysView(pub(crate) [&'static str; 4]);

impl RenderOnce for ReturnKeysView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let keys = self.0.join(" + ");
        div()
            // The rectangular panel must stay inside the window's cut corners.
            .mx(px(WINDOW_CUT))
            .h_full()
            .fill(Fill::Panel, cx.theme())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_by(Space::Tight)
            .child(heading(
                "return-how",
                1,
                "Hold all four left keys to regain control",
                Step::Strong,
            ))
            .child(
                div()
                    .id("return-keys")
                    .debug_selector(|| "return-keys".to_owned())
                    .role(Role::Label)
                    .aria_label(keys.clone())
                    .step(Step::Title)
                    .child(keys),
            )
    }
}
