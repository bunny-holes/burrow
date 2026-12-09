//! A fake for every port. Each is cheap to clone, and a clone the test keeps sees what the core did to the other.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use burrow_app::Snapshot;
use burrow_app::port::Sink;
use burrow_app::port::clock::Clock;
use burrow_app::port::discovery::{self, Discovery, Event};
use burrow_app::port::notifier::Notifier;
use burrow_app::port::presenter::Presenter;
use burrow_domain::{Computer, ComputerId, Nearby, Notice, Timestamp};

/// Long enough for any machine CI runs on; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);

/// A `Discovery` the test plays the network for, through the `NearbyNetwork` that comes with it.
pub struct FakeDiscovery {
    started: Sender<(Computer, Sink<Event>)>,
    stopped: Arc<Mutex<bool>>,
    refusal: Option<discovery::Error>,
}

/// The test's side of a `FakeDiscovery`: what this computer told the network, and computers to hear or lose.
pub struct NearbyNetwork {
    started: Receiver<(Computer, Sink<Event>)>,
    sink: Option<Sink<Event>>,
    stopped: Arc<Mutex<bool>>,
}

pub fn fake_discovery() -> (FakeDiscovery, NearbyNetwork) {
    let (started_tx, started_rx) = mpsc::channel();
    let stopped = Arc::new(Mutex::new(false));
    let fake = FakeDiscovery {
        started: started_tx,
        stopped: Arc::clone(&stopped),
        refusal: None,
    };
    let network = NearbyNetwork {
        started: started_rx,
        sink: None,
        stopped,
    };
    (fake, network)
}

impl FakeDiscovery {
    /// Starting fails with `error`, as when the OS refuses.
    #[must_use]
    pub fn refusing(mut self, error: discovery::Error) -> Self {
        self.refusal = Some(error);
        self
    }
}

impl Discovery for FakeDiscovery {
    fn start(
        &mut self,
        this_computer: &Computer,
        sink: Sink<Event>,
    ) -> Result<(), discovery::Error> {
        if let Some(error) = self.refusal.clone() {
            return Err(error);
        }
        // The test may have stopped listening; then nobody needs to know.
        let _ = self.started.send((this_computer.clone(), sink));
        Ok(())
    }

    fn stop(&mut self) {
        *lock(&self.stopped) = true;
    }
}

impl NearbyNetwork {
    /// Waits until the core starts discovery, and returns the computer it told the network about.
    pub fn wait_until_started(&mut self) -> Computer {
        let (this_computer, sink) = self
            .started
            .recv_timeout(PATIENCE)
            .expect("the core starts discovery when it starts");
        self.sink = Some(sink);
        this_computer
    }

    pub fn hear(&self, nearby: Nearby) {
        self.sink().send(Event::Heard(nearby));
    }

    pub fn lose(&self, id: ComputerId) {
        self.sink().send(Event::Gone(id));
    }

    pub fn is_stopped(&self) -> bool {
        *lock(&self.stopped)
    }

    fn sink(&self) -> &Sink<Event> {
        self.sink
            .as_ref()
            .expect("wait_until_started comes before the network says anything")
    }
}

/// A `Presenter` that keeps every snapshot it was given.
#[derive(Clone, Default)]
pub struct RecordingPresenter {
    snapshots: Arc<Mutex<Vec<Snapshot>>>,
}

impl RecordingPresenter {
    pub fn last(&self) -> Option<Snapshot> {
        lock(&self.snapshots).last().cloned()
    }

    pub fn count(&self) -> usize {
        lock(&self.snapshots).len()
    }
}

impl Presenter for RecordingPresenter {
    fn present(&mut self, snapshot: Snapshot) {
        lock(&self.snapshots).push(snapshot);
    }
}

/// A `Notifier` that keeps every notice it was asked to show.
#[derive(Clone, Default)]
pub struct RecordingNotifier {
    notices: Arc<Mutex<Vec<Notice>>>,
}

impl RecordingNotifier {
    pub fn notices(&self) -> Vec<Notice> {
        lock(&self.notices).clone()
    }
}

impl Notifier for RecordingNotifier {
    fn notify(&mut self, notice: &Notice) {
        lock(&self.notices).push(notice.clone());
    }
}

/// A `Clock` the test sets by hand.
#[derive(Clone, Default)]
pub struct ManualClock {
    now: Arc<Mutex<Timestamp>>,
}

impl ManualClock {
    pub fn set(&self, now: Timestamp) {
        *lock(&self.now) = now;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Timestamp {
        *lock(&self.now)
    }
}

/// A fake's record stays readable after a test thread panicked: the panic is the failure worth seeing.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
