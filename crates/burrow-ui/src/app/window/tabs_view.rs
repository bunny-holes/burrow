//! The tab strip down the desk window's left side: one tab for each page, the open page's tab marked.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, Orientation, ParentElement, RenderOnce, Role,
    StatefulInteractiveElement, Styled, Window, div, px, svg,
};

use crate::shared::assets::Icon;
use crate::shared::callback::Callback;
use crate::shared::theme::Theme;

const STRIP_WIDTH: f32 = 64.;
const TAB_SIZE: f32 = 48.;
const TAB_ICON_SIZE: f32 = 22.;
const BAR_WIDTH: f32 = 3.;

/// A page of the desk window, one for each tab, in the order the tabs stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Page {
    Desk,
    Settings,
    Log,
}

impl Page {
    pub(crate) const ALL: [Page; 3] = [Page::Desk, Page::Settings, Page::Log];

    /// What the toolbar's heading, the tab and a screen reader call the page.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Page::Desk => "Desk",
            Page::Settings => "Settings",
            Page::Log => "Log",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Page::Desk => Icon::Layout,
            Page::Settings => Icon::Settings,
            Page::Log => Icon::Log,
        }
    }

    /// The key the test hooks of this page's tab carry: `tab-desk`, `tab-desk-icon`.
    fn key(self) -> &'static str {
        match self {
            Page::Desk => "tab-desk",
            Page::Settings => "tab-settings",
            Page::Log => "tab-log",
        }
    }

    fn icon_key(self) -> &'static str {
        match self {
            Page::Desk => "tab-desk-icon",
            Page::Settings => "tab-settings-icon",
            Page::Log => "tab-log-icon",
        }
    }
}

pub(crate) struct TabsActions {
    /// Told which page's tab was pressed.
    pub(crate) on_select: Callback<Page>,
}

/// The draft's tab strip: one tab for each page down the window's left side, the open page's tab marked.
#[derive(IntoElement)]
pub(crate) struct TabsView {
    open: Page,
    actions: TabsActions,
}

impl TabsView {
    pub(crate) fn new(open: Page, actions: TabsActions) -> Self {
        Self { open, actions }
    }
}

impl RenderOnce for TabsView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let Self { open, actions } = self;
        let on_select = Rc::new(actions.on_select);
        div()
            .id("tab-strip")
            .debug_selector(|| "window-tabs".to_owned())
            .role(Role::TabList)
            .aria_label("Sections")
            .aria_orientation(Orientation::Vertical)
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .w(px(STRIP_WIDTH))
            .px(px(8.))
            .py(px(16.))
            .border_r_1()
            .border_color(theme.hair)
            .children(Page::ALL.into_iter().enumerate().map(|(index, page)| {
                let on_select = on_select.clone();
                tab(page, index, page == open, theme).on_click(move |_: &ClickEvent, window, cx| {
                    on_select(&page, window, cx);
                })
            }))
    }
}

/// One tab. The open page's has a bar on its left edge and its icon in the ink colour; the others show the ink colour
/// only under the pointer.
fn tab(page: Page, index: usize, open: bool, theme: Theme) -> gpui::Stateful<gpui::Div> {
    let icon_color = if open { theme.ink } else { theme.muted };
    let tab = div()
        .id(page.key())
        .group(page.key())
        .debug_selector(|| page.key().to_owned())
        .role(Role::Tab)
        .aria_label(page.name())
        .aria_selected(open)
        .aria_position_in_set(index + 1)
        .aria_size_of_set(Page::ALL.len())
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(TAB_SIZE))
        .cursor_pointer()
        .when(open, |tab| tab.bg(theme.panel2).child(bar(theme)));
    tab.child(
        div()
            .debug_selector(|| page.icon_key().to_owned())
            .size(px(TAB_ICON_SIZE))
            .flex_none()
            .child(
                svg()
                    .path(page.icon().path())
                    .size(px(TAB_ICON_SIZE))
                    .text_color(icon_color)
                    // The icon is what changes colour, so the hover is the tab's but the style is the icon's.
                    .when(!open, |icon| {
                        icon.group_hover(page.key(), move |style| style.text_color(theme.ink))
                    }),
            ),
    )
}

/// The accent bar down the open tab's left edge, 8px short of its top and bottom.
fn bar(theme: Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "tab-bar".to_owned())
        .absolute()
        .left_0()
        .top(px(8.))
        .bottom(px(8.))
        .w(px(BAR_WIDTH))
        .bg(theme.accent)
}
