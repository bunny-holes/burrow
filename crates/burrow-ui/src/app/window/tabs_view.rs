//! The tab strip down the desk window's left side: one tab for each page, the open page's tab marked.

use std::rc::Rc;

use crate::shared::callback::Callback;
use saseon::IconName;
use saseon::draw::{Cut, focus_ring, focus_visible};
use saseon::prelude::FluentBuilder as _;
use saseon::theme::Theme;
use saseon::tooltip::{Placement, Tooltip};
use saseon::{
    App, ClickEvent, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, Orientation,
    ParentElement, RenderOnce, Role, StatefulInteractiveElement, Styled, Window, div, px, svg,
};

use crate::shared::theme::accent_on_panel2;

const STRIP_WIDTH: f32 = 64.;
const TAB_HEIGHT: f32 = 48.;
const TAB_ICON_SIZE: f32 = 22.;
const BAR_WIDTH: f32 = 3.;
const DOT_SIZE: f32 = 8.;
/// How far the dot stands from the tab's top and right edges.
const DOT_INSET: f32 = 8.;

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

    pub(crate) fn icon(self) -> IconName {
        match self {
            Page::Desk => IconName::Layout,
            Page::Settings => IconName::Settings,
            Page::Log => IconName::Log,
        }
    }

    /// Where the page's tab stands, from 0.
    fn index(self) -> usize {
        self as usize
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
    shelf_waiting: bool,
}

impl TabsView {
    pub(crate) fn new(open: Page, actions: TabsActions) -> Self {
        Self {
            open,
            actions,
            shelf_waiting: false,
        }
    }

    /// Marks the Desk tab with a dot while a computer waits on its shelf and another page is open: the draft's
    /// `badge`.
    pub(crate) fn shelf_waiting(mut self, waiting: bool) -> Self {
        self.shelf_waiting = waiting;
        self
    }
}

impl RenderOnce for TabsView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let Self {
            open,
            actions,
            shelf_waiting,
        } = self;
        let on_select = Rc::new(actions.on_select);
        // A tab's focus is the View's own state (`design/UI.md`, "Where state lives"): the keys move it between tabs.
        let handles = Page::ALL.map(|page| tab_focus(page, window, cx));
        div()
            .id("tab-strip")
            .debug_selector(|| "window-tabs".to_owned())
            .role(Role::TabList)
            .aria_label("Sections")
            .aria_orientation(Orientation::Vertical)
            .on_key_down({
                let on_select = on_select.clone();
                let handles = handles.clone();
                move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let Some(page) = page_for_key(open, &event.keystroke.key) else {
                        return;
                    };
                    on_select(&page, window, cx);
                    handles[page.index()].focus(window, cx);
                    cx.stop_propagation();
                }
            })
            .flex()
            .flex_none()
            .flex_col()
            .relative()
            .gap(px(4.))
            .w(px(STRIP_WIDTH))
            .py(px(16.))
            .children(
                Page::ALL
                    .into_iter()
                    .zip(handles)
                    .map(|(page, handle)| Tab {
                        page,
                        open: page == open,
                        dot: shelf_waiting && page == Page::Desk && open != Page::Desk,
                        theme,
                        handle,
                        on_select: on_select.clone(),
                    }),
            )
            // Paint the divider over the last pixel so it takes no width from the tabs.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .border_r_1()
                    .border_color(theme.hair()),
            )
    }
}

fn tab_focus(page: Page, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(("tab-focus", page.index()), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// The page the key goes to from the `open` one, as the draft's `tabKeys`: down and right to the next, up and left to
/// the one before (the ends meet), Home to the first, End to the last. Any other key is not the tabs'.
fn page_for_key(open: Page, key: &str) -> Option<Page> {
    let count = Page::ALL.len();
    let to = match key {
        "down" | "right" => (open.index() + 1) % count,
        "up" | "left" => (open.index() + count - 1) % count,
        "home" => 0,
        "end" => count - 1,
        _ => return None,
    };
    Some(Page::ALL[to])
}

/// One tab. The open page's has a bar on its left edge and its icon in the ink colour; the others show the ink colour
/// only under the pointer. Only the open tab is a stop of the Tab key; the arrow keys go between the tabs. Its name
/// floats at its right while the pointer is on it or the keyboard has the focus, and the keyboard's focus has a ring. A
/// `dot` in its top right corner says news waits on the page; a screen reader is not told, as in the draft.
#[derive(IntoElement)]
struct Tab {
    page: Page,
    open: bool,
    dot: bool,
    theme: Theme,
    handle: FocusHandle,
    on_select: Rc<Callback<Page>>,
}

impl RenderOnce for Tab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            page,
            open,
            dot,
            theme,
            handle,
            on_select,
        } = self;
        let hovered = window.use_keyed_state(("tab-hover", page.index()), cx, |_, _| false);
        let ring = focus_visible(&handle, window);
        let named = *hovered.read(cx) || ring;
        let icon_color = if open { theme.ink() } else { theme.muted() };
        let pressed = handle.clone();
        div()
            .id(page.key())
            .group(page.key())
            .debug_selector(|| page.key().to_owned())
            .track_focus(&handle.tab_stop(open))
            .role(Role::Tab)
            .aria_label(page.name())
            .aria_selected(open)
            .aria_position_in_set(page.index() + 1)
            .aria_size_of_set(Page::ALL.len())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(TAB_HEIGHT))
            .cursor_pointer()
            .when(open, |tab| tab.bg(theme.panel2()).child(bar(&theme)))
            .when(dot, |tab| tab.child(news_dot(&theme)))
            // A press does not move the focus by itself, as the draft's button does.
            .on_click(move |_: &ClickEvent, window, cx| {
                on_select(&page, window, cx);
                pressed.focus(window, cx);
            })
            .on_hover(move |&on, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = on;
                    cx.notify();
                });
            })
            .child(
                div()
                    .debug_selector(|| page.icon_key().to_owned())
                    .relative()
                    .size(px(TAB_ICON_SIZE))
                    .flex_none()
                    .child(
                        svg()
                            .path(page.icon().path())
                            .size(px(TAB_ICON_SIZE))
                            .text_color(icon_color)
                            // The icon is what changes colour, so the hover is the tab's but the style is the icon's.
                            .when(!open, |icon| {
                                icon.group_hover(page.key(), move |style| {
                                    style.text_color(theme.ink())
                                })
                            }),
                    )
                    // The tab touches the frame, so put the keyboard ring around the icon inside it.
                    .when(ring, |icon| {
                        icon.child(focus_ring(Cut::default(), theme.ring()))
                    }),
            )
            .when(named, |tab| {
                tab.child(Tooltip::new(page.name()).placement(Placement::Right))
            })
    }
}

/// The accent bar down the open tab's left edge, 8px short of its top and bottom. The open tab is `panel2`.
fn bar(theme: &Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "tab-bar".to_owned())
        .absolute()
        .left_0()
        .top(px(8.))
        .bottom(px(8.))
        .w(px(BAR_WIDTH))
        .bg(accent_on_panel2(theme))
}

/// The accent square in a tab's top right corner.
fn news_dot(theme: &Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "tab-dot".to_owned())
        .absolute()
        .top(px(DOT_INSET))
        .right(px(DOT_INSET))
        .size(px(DOT_SIZE))
        .bg(theme.accent())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_walk_round_the_tabs() {
        let next = |open, key| page_for_key(open, key);

        assert_eq!(next(Page::Desk, "down"), Some(Page::Settings));
        assert_eq!(next(Page::Desk, "right"), Some(Page::Settings));
        assert_eq!(
            next(Page::Log, "down"),
            Some(Page::Desk),
            "past the last comes the first"
        );
        assert_eq!(next(Page::Log, "right"), Some(Page::Desk));
        assert_eq!(next(Page::Settings, "up"), Some(Page::Desk));
        assert_eq!(next(Page::Settings, "left"), Some(Page::Desk));
        assert_eq!(
            next(Page::Desk, "up"),
            Some(Page::Log),
            "before the first comes the last"
        );
        assert_eq!(next(Page::Desk, "left"), Some(Page::Log));
        assert_eq!(next(Page::Settings, "home"), Some(Page::Desk));
        assert_eq!(next(Page::Settings, "end"), Some(Page::Log));
        assert_eq!(next(Page::Desk, "home"), Some(Page::Desk));
        assert_eq!(next(Page::Log, "end"), Some(Page::Log));
        for key in ["a", "enter", "tab", "space", "1", "pageup"] {
            assert_eq!(next(Page::Desk, key), None, "{key} is not the tabs'");
        }
    }
}
