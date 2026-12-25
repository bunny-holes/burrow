use burrow_app::Snapshot;
use saseon::{Context, IntoElement, Pixels, Render, Size, Window};

use super::debug_view::{DebugActions, DebugState, DebugView, debug_window_size};
use crate::pages::debug::api;

/// The debug window's content. It draws the last snapshot's computers and facts and holds no rule: which keys the
/// connections agreed on was decided by the core.
pub(crate) struct DebugScreen {
    state: DebugState,
}

impl DebugScreen {
    /// Before the core has presented anything: no computers and every fact unknown.
    pub(crate) fn new() -> Self {
        Self {
            state: DebugState::default(),
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        self.state = api::debug_state(snapshot);
        cx.notify();
    }

    /// The size of a window that shows exactly what the screen shows: it grows with the computers on the desk.
    pub(crate) fn window_size(&self) -> Size<Pixels> {
        debug_window_size(&self.state)
    }
}

impl Render for DebugScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let actions = DebugActions {
            on_close: Box::new(|_, window, _| window.remove_window()),
        };
        DebugView::new(self.state.clone(), actions)
    }
}
