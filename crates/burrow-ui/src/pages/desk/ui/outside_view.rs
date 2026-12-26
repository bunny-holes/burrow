use saseon::empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle};
use saseon::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};

use crate::entities::place::PlaceMark;

/// The board's own shape: five cells by three, four to three each.
const BOARD_ASPECT: f32 = 20. / 9.;
const MARK_SIZE: f32 = 40.;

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
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let OutsideState { heading, why } = self.state;
        div()
            .id("outside")
            .debug_selector(|| "outside".to_owned())
            .role(Role::Region)
            .aria_label("Outside")
            .w_full()
            .aspect_ratio(BOARD_ASPECT)
            .flex()
            .child(
                Empty::new().h_full().header(
                    EmptyHeader::new()
                        .media(EmptyMedia::new().child(PlaceMark::new(None, MARK_SIZE)))
                        .title(
                            EmptyTitle::new()
                                .accessibility_label(heading.clone())
                                .child(heading),
                        )
                        .description(
                            EmptyDescription::new()
                                .accessibility_label(why.clone())
                                .child(why),
                        ),
                ),
            )
    }
}
