//! The desk window as the draft's `AppWindow` frames it: the plate, the title bar, the toolbar, the tabs beside the panel
//! and the footer.

use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    Styled, Window, div, px,
};

use crate::app::window::TitleBarView;
use crate::shared::callback::Callback;
use crate::shared::draw::{Corner, Cut, mark, plate};
use crate::shared::theme::Theme;

/// How much the window's top right and bottom left corners are cut.
const WINDOW_CUT: f32 = 30.;
/// The power button's 48px and 16px above and below it, then the 1px line under the row. The row keeps the draft's
/// height while it is empty.
const TOOLBAR_HEIGHT: f32 = 81.;
const TABS_WIDTH: f32 = 64.;
const FOOTER_HEIGHT: f32 = 36.;

/// The desk window as the draft draws it: the cut-corner plate, the title bar, the toolbar, the tabs beside the panel,
/// and the footer. The panel shows whatever page the caller gives it.
#[derive(IntoElement)]
pub(crate) struct WindowView {
    on_close: Callback<ClickEvent>,
    panel: AnyElement,
}

impl WindowView {
    pub(crate) fn new(on_close: Callback<ClickEvent>, panel: impl IntoElement) -> Self {
        Self {
            on_close,
            panel: panel.into_any_element(),
        }
    }
}

impl RenderOnce for WindowView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        // The 1px padding keeps the rows inside the plate's line, as the draft's border does.
        div()
            .relative()
            .size_full()
            .p(px(1.))
            .child(plate(
                Cut::top_right_and_bottom_left(WINDOW_CUT),
                Some(theme.panel),
                Some(theme.ink),
            ))
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(mark(Corner::TopLeft, theme.hair))
                    .child(mark(Corner::BottomRight, theme.hair))
                    .child(TitleBarView::new(self.on_close))
                    .child(
                        div()
                            .debug_selector(|| "window-toolbar".to_owned())
                            .flex()
                            .flex_none()
                            .items_center()
                            .h(px(TOOLBAR_HEIGHT))
                            .px(px(20.))
                            .py(px(16.))
                            .border_b_1()
                            .border_color(theme.hair),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h(px(0.))
                            .child(
                                div()
                                    .debug_selector(|| "window-tabs".to_owned())
                                    .flex()
                                    .flex_none()
                                    .flex_col()
                                    .items_center()
                                    .gap(px(4.))
                                    .w(px(TABS_WIDTH))
                                    .px(px(8.))
                                    .py(px(16.))
                                    .border_r_1()
                                    .border_color(theme.hair),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "window-panel".to_owned())
                                    .relative()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(self.panel),
                            ),
                    )
                    .child(
                        div()
                            .debug_selector(|| "window-footer".to_owned())
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(16.))
                            .min_h(px(FOOTER_HEIGHT))
                            .pl(px(48.))
                            .pr(px(20.))
                            .border_t_1()
                            .border_color(theme.hair),
                    ),
            )
    }
}
