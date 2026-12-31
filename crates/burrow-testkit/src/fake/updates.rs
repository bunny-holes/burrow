use burrow_app::port::Sink;
use burrow_app::port::updates::{Error, Event, Release, Updates};

/// The releases for one installation. Without an installed version it is a source build.
#[derive(Default)]
pub struct FakeUpdates {
    pub installed: Option<Release>,
    pub releases: Vec<Release>,
    prepared: Option<Release>,
}

impl FakeUpdates {
    pub fn offering(installed: Release, releases: Vec<Release>) -> Self {
        Self {
            installed: Some(installed),
            releases,
            prepared: None,
        }
    }
}

impl Updates for FakeUpdates {
    fn installed(&self) -> Option<Release> {
        self.installed
    }

    fn list(&mut self, sink: Sink<Event>) {
        sink.send(Event::Listed(self.releases.clone()));
    }

    fn prepare(&mut self, release: Release, sink: Sink<Event>) {
        assert!(self.releases.contains(&release));
        self.prepared = Some(release);
        sink.send(Event::Prepared);
    }

    fn install(&mut self) -> Result<(), Error> {
        self.installed = Some(self.prepared.take().ok_or(Error::Install)?);
        Ok(())
    }

    fn cancel(&mut self) {
        self.prepared = None;
    }
}
