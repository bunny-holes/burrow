use saseon::a11y::static_text;
use saseon::theme::{DISPLAY, SANS, Theme};
use saseon::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::entities::place::PlaceMark;

/// The board's own shape: eighty to thirty-six.
const BOARD_ASPECT: f32 = 80. / 36.;

/// This computer is on a network that is no place, so there is no desk to draw: what stands in the board's room says so.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct OutsideState {
    pub(crate) heading: SharedString,
    pub(crate) why: SharedString,
}

#[derive(IntoElement)]
pub(crate) struct OutsideView {
    pub(crate) state: OutsideState,
}

impl RenderOnce for OutsideView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let OutsideState { heading, why } = self.state;
        div()
            .id("outside")
            .debug_selector(|| "outside".to_owned())
            .role(Role::Region)
            .aria_label("Outside")
            .w_full()
            .aspect_ratio(BOARD_ASPECT)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .border_1()
            .border_color(theme.hair())
            .bg(theme.panel2())
            .font_family(SANS)
            .child(
                div()
                    .text_color(theme.muted())
                    .child(PlaceMark::new(None, 44.)),
            )
            .child(
                div()
                    .id("outside-heading")
                    .role(Role::Heading)
                    .aria_level(3)
                    .aria_label(heading.clone())
                    .font_family(DISPLAY)
                    .text_size(px(24.))
                    .line_height(px(30.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.ink())
                    .child(heading),
            )
            .child(static_text(
                "outside-why",
                why.clone(),
                div()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .text_color(theme.muted())
                    .child(why),
            ))
    }
}
