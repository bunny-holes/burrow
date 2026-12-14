use burrow_app::{Outbox, Snapshot};
use gpui::{Context, IntoElement, Render, Window, div};

use super::pointer_view::{PointerActions, PointerState, PointerView};
use crate::pages::pointer::api;

/// The pointer window's content: what the last snapshot says of control, and the button that sends the core its
/// message. It holds no rule: which way control went and how it comes back is the core's.
pub(crate) struct PointerScreen {
    state: Option<PointerState>,
    to_core: Outbox,
}

impl PointerScreen {
    pub(crate) fn new(to_core: Outbox) -> Self {
        Self {
            state: None,
            to_core,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let state = api::pointer_state(snapshot);
        if state != self.state {
            self.state = state;
            cx.notify();
        }
    }

    /// Whether the window has something to show: the mouse and keyboard are away from their own computer.
    pub(crate) fn wanted(&self) -> bool {
        self.state.is_some()
    }
}

impl Render for PointerScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let Some(state) = self.state.clone() else {
            return div().into_any_element();
        };
        let to_core = self.to_core.clone();
        PointerView {
            state,
            actions: PointerActions {
                on_bring_back: Box::new(move |_, _, _| to_core.send(api::bring_pointer_back())),
            },
        }
        .into_any_element()
    }
}
