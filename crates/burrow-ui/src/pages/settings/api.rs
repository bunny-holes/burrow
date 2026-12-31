//! The update switch shows what is saved even on a build that cannot replace itself.

use burrow_app::{Snapshot, UpdateStatus};

use super::ui::SettingsState;

pub(super) fn settings_state(snapshot: &Snapshot) -> SettingsState {
    let updates = snapshot.automatic_updates;
    let detail = match updates.status {
        UpdateStatus::Ready => "Updates from GitHub Releases restart Burrow immediately.",
        UpdateStatus::Unsupported => {
            "This build can’t update itself. Your choice applies to supported releases."
        }
        UpdateStatus::PermissionNeeded => {
            "Burrow can’t replace this app. Install the update manually."
        }
        UpdateStatus::Failed => "Burrow couldn’t update. It will try again in an hour.",
        UpdateStatus::NotSaved => "Couldn’t save your choice. It applies until Burrow quits.",
        UpdateStatus::Unreadable => "Couldn’t read your choice. Automatic updates are off.",
    };
    SettingsState {
        automatic_updates: Some(updates.enabled),
        update_detail: detail,
        ..SettingsState::default()
    }
}
