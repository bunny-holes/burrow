//! The tabs down the desk window's left side: one for each page, the open page's marked.

use saseon::tab::{Tab, TabBar};
use saseon::{App, Axis, IconName, IntoElement, RenderOnce, Window};

use crate::shared::callback::Callback;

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
}

pub(crate) struct TabsActions {
    /// Told which page's tab was chosen.
    pub(crate) on_select: Callback<Page>,
}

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
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            open,
            actions: TabsActions { on_select },
            shelf_waiting,
        } = self;
        TabBar::new("window-tabs")
            .axis(Axis::Vertical)
            .accessibility_label("Sections")
            .children(Page::ALL.map(|page| {
                Tab::new()
                    .icon(page.icon())
                    .tooltip(page.name())
                    .dot(shelf_waiting && page == Page::Desk)
            }))
            .selected_index(open.index())
            .on_click(move |&index, window, cx| {
                if let Some(page) = Page::ALL.get(index) {
                    on_select(page, window, cx);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_stands_where_its_page_is_listed() {
        for page in Page::ALL {
            assert_eq!(Page::ALL[page.index()], page);
        }
    }
}
