//! Updates follow the user's preference even while sharing is stopped.

use std::time::Duration;

use burrow_domain::Timestamp;

use crate::port::store;
use crate::port::updates::{Channel, Error, Event, Release};
use crate::{AutomaticUpdates, Changed, Effect, UpdateStatus};

const FIRST_CHECK: Duration = Duration::from_secs(30);
const EVERY: Duration = Duration::from_hours(6);
const RETRY: Duration = Duration::from_hours(1);

#[derive(Default)]
pub(crate) struct Updates {
    installed: Option<Release>,
    pub(crate) setting: AutomaticUpdates,
    step: Step,
}

#[derive(Default, PartialEq, Eq)]
enum Step {
    #[default]
    Idle,
    Waiting(Timestamp),
    Listing,
    Preparing,
    Installing,
}

impl Updates {
    pub(crate) fn load(
        installed: Option<Release>,
        stored: Result<Option<bool>, store::Error>,
    ) -> Self {
        let mut updates = Self {
            installed,
            ..Self::default()
        };
        match stored {
            Ok(choice) => updates.choose(choice.unwrap_or(true)),
            Err(error) => {
                // An unreadable preference might have been an opt-out.
                tracing::warn!(%error, "could not read the automatic update setting");
                updates.setting = AutomaticUpdates {
                    enabled: false,
                    status: UpdateStatus::Unreadable,
                };
            }
        }
        updates
    }

    fn choose(&mut self, enabled: bool) {
        self.setting = AutomaticUpdates {
            enabled,
            status: if self.installed.is_some() {
                UpdateStatus::Ready
            } else {
                UpdateStatus::Unsupported
            },
        };
    }

    pub(crate) fn start(&mut self, now: Timestamp) {
        if self.setting.enabled && self.installed.is_some() {
            self.step = Step::Waiting(now + FIRST_CHECK);
        }
    }

    pub(crate) fn wake_at(&self) -> Option<Timestamp> {
        match self.step {
            Step::Waiting(at) => Some(at),
            _ => None,
        }
    }

    pub(crate) fn check(&mut self, now: Timestamp, effects: &mut Vec<Effect>) {
        if self.wake_at().is_some_and(|at| now >= at) {
            tracing::info!("checking for automatic updates");
            self.step = Step::Listing;
            effects.push(Effect::ListUpdates);
        }
    }

    pub(crate) fn set(
        &mut self,
        now: Timestamp,
        enabled: bool,
        effects: &mut Vec<Effect>,
    ) -> Changed {
        if enabled == self.setting.enabled {
            return Changed::No;
        }
        self.choose(enabled);
        self.stop(effects);
        effects.push(Effect::KeepAutomaticUpdates(enabled));
        if enabled && self.installed.is_some() {
            self.step = Step::Waiting(now);
        }
        Changed::Yes
    }

    pub(crate) fn stop(&mut self, effects: &mut Vec<Effect>) {
        if matches!(self.step, Step::Listing | Step::Preparing) {
            effects.push(Effect::CancelUpdate);
        }
        self.step = Step::Idle;
    }

    pub(crate) fn heard(
        &mut self,
        now: Timestamp,
        event: Event,
        effects: &mut Vec<Effect>,
    ) -> Changed {
        let Some(current) = self.installed else {
            return Changed::No;
        };
        match (&self.step, event) {
            (Step::Listing, Event::Listed(releases)) => {
                let next = releases
                    .into_iter()
                    .filter(|release| *release > current)
                    .filter(|release| {
                        current.channel != Channel::Stable || release.channel == Channel::Stable
                    })
                    .max();
                if let Some(release) = next {
                    tracing::info!(?release, "preparing an automatic update");
                    self.step = Step::Preparing;
                    effects.push(Effect::PrepareUpdate(release));
                } else {
                    tracing::info!(
                        "automatic update check finished without a newer compatible release"
                    );
                    self.step = Step::Waiting(now + EVERY);
                    if matches!(
                        self.setting.status,
                        UpdateStatus::Failed | UpdateStatus::PermissionNeeded
                    ) {
                        self.setting.status = UpdateStatus::Ready;
                        return Changed::Yes;
                    }
                }
            }
            (Step::Preparing, Event::Prepared) => {
                tracing::info!("installing a verified automatic update");
                self.step = Step::Installing;
                effects.push(Effect::InstallUpdate);
            }
            (Step::Listing | Step::Preparing, Event::Failed(error)) => {
                return self.failed(now, error);
            }
            _ => {}
        }
        Changed::No
    }

    pub(crate) fn installing(&self) -> bool {
        self.step == Step::Installing
    }

    pub(crate) fn failed(&mut self, now: Timestamp, error: Error) -> Changed {
        tracing::warn!(%error, "automatic update failed, keeping the current app");
        self.step = Step::Waiting(now + RETRY);
        if self.setting.status != UpdateStatus::NotSaved {
            self.setting.status = match error {
                Error::PermissionNeeded => UpdateStatus::PermissionNeeded,
                _ => UpdateStatus::Failed,
            };
        }
        Changed::Yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_updates_choose_a_newer_release_and_cancel_before_installing() {
        let release = |channel| Release {
            version: [2, 0, 0],
            channel,
        };
        let current = release(Channel::Preview(2));
        let newer = release(Channel::Preview(10));
        let mut updates = Updates::load(Some(current), Ok(None));
        let now = Timestamp::default();
        let mut effects = Vec::new();
        updates.start(now);
        updates.check(now + FIRST_CHECK, &mut effects);
        let _ = updates.heard(now, Event::Listed(vec![newer, current]), &mut effects);
        let _ = updates.set(now, false, &mut effects);
        let _ = updates.heard(now, Event::Prepared, &mut effects);
        assert_eq!(
            effects,
            [
                Effect::ListUpdates,
                Effect::PrepareUpdate(newer),
                Effect::CancelUpdate,
                Effect::KeepAutomaticUpdates(false)
            ]
        );
        assert_eq!(updates.wake_at(), None);

        let mut stable = Updates::load(Some(release(Channel::Stable)), Ok(Some(false)));
        stable.start(now);
        assert_eq!(stable.wake_at(), None);
        let _ = stable.set(now, true, &mut effects);
        stable.check(now, &mut effects);
        let preview = Release {
            version: [2, 1, 0],
            channel: Channel::Preview(1),
        };
        let _ = stable.heard(now, Event::Listed(vec![preview]), &mut effects);
        assert_eq!(stable.wake_at(), Some(now + EVERY));
    }
}
