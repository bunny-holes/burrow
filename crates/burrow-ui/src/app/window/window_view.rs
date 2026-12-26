//! The desk window: the title bar, the toolbar, the tabs beside the panel and the footer. The tabs choose the page the
//! panel shows. What stands over the window (a dialog, a notice, a toast) goes through saseon's `WindowExt`.

use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::component::Size;
use saseon::space::Space;
use saseon::status_bar::StatusBar;
use saseon::window_border::WINDOW_CUT;
use saseon::{
    AnyElement, App, ClickEvent, IconName, InteractiveElement as _, IntoElement,
    ParentElement as _, Placement, RenderOnce, Role, Selectable as _, Sizable as _,
    StatefulInteractiveElement as _, Styled as _, StyledExt as _, ThemeStyled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::app::window::{Page, TabsActions, TabsView, TitleBarView, ToolbarState, ToolbarView};
use crate::shared::callback::Callback;

/// The version the footer shows. It is the workspace's, and every crate takes it from there (`version.workspace`).
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The footer's first item stands past the window's cut corner, and its last short of the mark in the other.
const FOOTER_START: f32 = WINDOW_CUT + Space::Near.px();
const FOOTER_END: f32 = Space::Margin.px();

#[expect(
    clippy::struct_field_names,
    reason = "every View's callbacks are named `on_…`, as the others' are"
)]
pub(crate) struct WindowActions {
    pub(crate) on_close: Callback<ClickEvent>,
    /// Told which page's tab was chosen.
    pub(crate) on_select_page: Callback<Page>,
    /// The debug button in the footer was pressed.
    pub(crate) on_toggle_debug: Callback<ClickEvent>,
    /// The run button was held long enough.
    pub(crate) on_run: Callback<()>,
}

/// The open page is the toolbar's; the panel shows whatever the caller gives it for that page.
#[derive(IntoElement)]
pub(crate) struct WindowView {
    actions: WindowActions,
    toolbar: ToolbarState,
    /// Where this computer is, in the toolbar.
    place: Option<AnyElement>,
    panel: AnyElement,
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
            place: None,
            panel: panel.into_any_element(),
            shelf_waiting: false,
            debug_open: false,
        }
    }

    /// Puts `place` beside the page's name in the toolbar.
    pub(crate) fn place(mut self, place: impl IntoElement) -> Self {
        self.place = Some(place.into_any_element());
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
    fn render(self, _window: &mut Window, _: &mut App) -> impl IntoElement {
        let WindowActions {
            on_close,
            on_select_page,
            on_toggle_debug,
            on_run,
        } = self.actions;
        let open = self.toolbar.page;
        // saseon's root draws the window's edge round this; the rows fill the window inside it.
        div()
            .size_full()
            .v_flex()
            .child(TitleBarView::new(on_close))
            .child(ToolbarView::new(self.toolbar, on_run).when_some(self.place, ToolbarView::place))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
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
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .id("tab-panel")
                                    .role(Role::TabPanel)
                                    .aria_label(open.name())
                                    .size_full()
                                    .pad(Space::Section)
                                    .child(self.panel),
                            ),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "window-footer".to_owned())
                    .flex_none()
                    .child(footer(self.debug_open, on_toggle_debug)),
            )
    }
}

/// The button that opens the debug window and closes it again, pressed in while it is open, and the version.
fn footer(debug_open: bool, on_toggle_debug: Callback<ClickEvent>) -> StatusBar {
    let debug = Button::icon_only("debug-window", IconName::Pulse, "Debug window")
        .ghost()
        .with_size(Size::Small)
        .tooltip_placement(Placement::Top)
        .toggled(debug_open)
        .selected(debug_open)
        .on_click(move |event, window, cx| on_toggle_debug(event, window, cx));
    let version = static_text(
        "app-version",
        VERSION,
        div()
            .debug_selector(|| "app-version".to_owned())
            .child(VERSION),
    );
    StatusBar::new()
        .pl(px(FOOTER_START))
        .pr(px(FOOTER_END))
        .left(debug)
        .right(version)
}
