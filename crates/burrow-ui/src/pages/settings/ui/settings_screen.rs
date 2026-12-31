use burrow_app::{Msg, Outbox, Snapshot};
use saseon::{Context, IntoElement, Render, Window};

use super::settings_view::{SettingsActions, SettingsState, SettingsView};
use crate::pages::settings::api;

pub(crate) struct SettingsScreen {
    state: SettingsState,
    to_core: Outbox,
}

impl SettingsScreen {
    pub(crate) fn new(to_core: Outbox) -> Self {
        Self {
            state: SettingsState::default(),
            to_core,
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let state = api::settings_state(snapshot);
        if state != self.state {
            self.state = state;
            cx.notify();
        }
    }
}

impl Render for SettingsScreen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let to_core = self.to_core.clone();
        SettingsView::new(
            self.state.clone(),
            SettingsActions {
                automatic_updates: Box::new(move |enabled| {
                    to_core.send(Msg::SetAutomaticUpdates(enabled));
                }),
            },
        )
    }
}
