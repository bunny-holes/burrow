use std::sync::Arc;

use burrow_app::port::Sink;
use burrow_app::port::remote_desktop::{Event, RemoteDesktop};
use burrow_domain::RemoteDesktopStatus;

use super::Observed;

#[derive(Default)]
struct Record {
    /// `None` on a system without Remote Desktop.
    status: Option<RemoteDesktopStatus>,
    /// What turning it on comes to, when that is not `On`.
    stays: Option<RemoteDesktopStatus>,
    turned_on: usize,
}

/// Remote Desktop to a computer as the test sets it. By default the system has none, so the core never reads it.
#[derive(Clone)]
pub struct FakeRemoteDesktop {
    record: Arc<Observed<Record>>,
}

impl Default for FakeRemoteDesktop {
    fn default() -> Self {
        Self {
            record: Observed::new(),
        }
    }
}

impl FakeRemoteDesktop {
    /// A computer whose settings say `status` until the test sets them again or they are turned on.
    pub fn set_to(status: RemoteDesktopStatus) -> Self {
        let remote_desktop = Self::default();
        remote_desktop.set(status);
        remote_desktop
    }

    /// What the next check reads, as when the user changes Windows's own setting.
    pub fn set(&self, status: RemoteDesktopStatus) {
        self.record.change(|record| record.status = Some(status));
    }

    /// Turning it on fails from now on, and it stays `status`.
    pub fn stay(&self, status: RemoteDesktopStatus) {
        self.record.change(|record| record.stays = Some(status));
    }

    /// How many times the core asked to turn it on.
    pub fn turned_on(&self) -> usize {
        self.record.lock().turned_on
    }
}

impl RemoteDesktop for FakeRemoteDesktop {
    fn exists(&self) -> bool {
        self.record.lock().status.is_some()
    }

    /// Answers on the calling thread.
    fn check(&mut self, sink: Sink<Event>) {
        let status = self.record.lock().status;
        sink.send(Event::Checked(
            status.unwrap_or(RemoteDesktopStatus::Unreadable),
        ));
    }

    /// Answers on the calling thread.
    fn turn_on(&mut self, sink: Sink<Event>) {
        let status = self.record.change(|record| {
            record.turned_on += 1;
            let before = record.status.unwrap_or(RemoteDesktopStatus::Unreadable);
            // As the port says: only what is off is turned on.
            let after = match before {
                RemoteDesktopStatus::Off => record.stays.unwrap_or(RemoteDesktopStatus::On),
                _ => before,
            };
            record.status = Some(after);
            after
        });
        sink.send(Event::Tried(status));
    }
}
