//! The desk window as the draft's `AppWindow` frames it: the plate, the title bar, the toolbar, the tabs beside the panel
//! and the footer. The tabs choose the page the panel shows.

use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use saseon::a11y::static_text;
use saseon::callback::Callback;
use saseon::draw::{Corner, Cut, mark, plate};
use saseon::text::micro;
use saseon::theme::Theme;

use super::debug_button::DebugButton;
use super::run_button_view::RunActions;
use crate::app::window::{Page, TabsActions, TabsView, TitleBarView, ToolbarState, ToolbarView};

/// How much the window's top right and bottom left corners are cut.
const WINDOW_CUT: f32 = 30.;
const FOOTER_HEIGHT: f32 = 36.;

/// The version the footer shows. It is the workspace's, and every crate takes it from there (`version.workspace`).
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) struct WindowActions {
    pub(crate) on_close: Callback<ClickEvent>,
    /// Told which page's tab was pressed.
    pub(crate) on_select_page: Callback<Page>,
    /// The debug button in the footer was pressed.
    pub(crate) on_toggle_debug: Callback<ClickEvent>,
    /// What the run button reports: a press, a let-go, the pointer on it.
    pub(crate) run: RunActions,
}

/// The desk window as the draft draws it: the cut-corner plate, the title bar, the toolbar, the tabs beside the panel,
/// and the footer. The open page is the toolbar's; the panel shows whatever the caller gives it for that page.
#[derive(IntoElement)]
pub(crate) struct WindowView {
    actions: WindowActions,
    toolbar: ToolbarState,
    panel: AnyElement,
    /// What floats over the panel's top right whichever page is open; nothing by default.
    notice: Option<AnyElement>,
    /// Whether a computer waits on the Desk page's shelf, for the Desk tab's dot.
    shelf_waiting: bool,
    /// Whether the debug window is open, which the footer's button shows.
    debug_open: bool,
}

impl WindowView {
    pub(crate) fn new(
        actions: WindowActions,
        toolbar: ToolbarState,
        panel: impl IntoElement,
    ) -> Self {
        Self {
            actions,
            toolbar,
            panel: panel.into_any_element(),
            notice: None,
            shelf_waiting: false,
            debug_open: false,
        }
    }

    /// Floats `notice` over the panel's top right. It is drawn after the page, so the Tab key reaches it after the
    /// page's own stops.
    pub(crate) fn notice(mut self, notice: impl IntoElement) -> Self {
        self.notice = Some(notice.into_any_element());
        self
    }

    /// Tells the tabs whether a computer waits on the shelf of the Desk page.
    pub(crate) fn shelf_waiting(mut self, waiting: bool) -> Self {
        self.shelf_waiting = waiting;
        self
    }

    /// Tells the footer's debug button whether the debug window is open.
    pub(crate) fn debug_open(mut self, open: bool) -> Self {
        self.debug_open = open;
        self
    }
}

impl RenderOnce for WindowView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let WindowActions {
            on_close,
            on_select_page,
            on_toggle_debug,
            run,
        } = self.actions;
        let open = self.toolbar.page;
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
                    .child(TitleBarView::new(on_close))
                    .child(ToolbarView::new(self.toolbar, run))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h(px(0.))
                            .child(
                                TabsView::new(
                                    open,
                                    TabsActions {
                                        on_select: on_select_page,
                                    },
                                )
                                .shelf_waiting(self.shelf_waiting),
                            )
                            .child(
                                div()
                                    .debug_selector(|| "window-panel".to_owned())
                                    .relative()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .id("tab-panel")
                                            .role(Role::TabPanel)
                                            .aria_label(open.name())
                                            .size_full()
                                            // The draft's tabpanel is `md:p-6`: every page stands 24px inside it.
                                            .p(px(24.))
                                            .child(self.panel),
                                    )
                                    .children(self.notice),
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
                            .border_color(theme.hair)
                            .text_color(theme.muted)
                            .child(DebugButton::new(self.debug_open, on_toggle_debug, theme))
                            // Drawn in capitals, read as the version is written.
                            .child(static_text(
                                "app-version",
                                VERSION,
                                micro(&VERSION.to_uppercase())
                                    .debug_selector(|| "app-version".to_owned())
                                    .ml_auto(),
                            )),
                    ),
            )
    }
}
