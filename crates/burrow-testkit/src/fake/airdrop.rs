use std::sync::Arc;

use burrow_app::port::Sink;
use burrow_app::port::airdrop::{AirDrop, Event, Visibility};

use super::Observed;

#[derive(Default)]
struct Record {
    /// `None` on a computer without `AirDrop`.
    visibility: Option<Visibility>,
    checks: usize,
    settings_opened: usize,
}

/// `AirDrop` as the test sets it. By default the computer has none, so the core never checks it.
#[derive(Clone)]
pub struct FakeAirDrop {
    record: Arc<Observed<Record>>,
}

impl Default for FakeAirDrop {
    fn default() -> Self {
        Self {
            record: Observed::new(),
        }
    }
}

impl FakeAirDrop {
    /// A computer with `AirDrop`, set to `visibility` until the test sets it again.
    pub fn set_to(visibility: Visibility) -> Self {
        let airdrop = Self::default();
        airdrop.set(visibility);
        airdrop
    }

    /// What the next check reads, as when the user turns `AirDrop` on or off.
    pub fn set(&self, visibility: Visibility) {
        self.record
            .change(|record| record.visibility = Some(visibility));
    }

    pub fn checks(&self) -> usize {
        self.record.lock().checks
    }

    /// Waits until the core opened `AirDrop`'s settings `times` times in all.
    pub fn wait_for_settings_opened(&self, times: usize) {
        self.record
            .wait_until("opening AirDrop's settings", |record| {
                record.settings_opened >= times
            });
    }

    pub fn settings_opened(&self) -> usize {
        self.record.lock().settings_opened
    }
}

impl AirDrop for FakeAirDrop {
    fn exists(&self) -> bool {
        self.record.lock().visibility.is_some()
    }

    /// Answers on the calling thread.
    fn check(&mut self, sink: Sink<Event>) {
        let visibility = self.record.change(|record| {
            record.checks += 1;
            record.visibility.unwrap_or(Visibility::Hidden)
        });
        sink.send(Event::Checked(visibility));
    }

    fn open_settings(&self) {
        self.record.change(|record| record.settings_opened += 1);
    }
}
