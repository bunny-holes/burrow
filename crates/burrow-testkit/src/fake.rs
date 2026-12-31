//! A fake for every port. Each is cheap to clone, and a clone the test keeps sees what the core did to the other.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use burrow_app::Snapshot;
use burrow_app::port::Sink;
use burrow_app::port::clock::Clock;
use burrow_app::port::discovery::{self, Discovery, Event};
use burrow_app::port::notifier::Notifier;
use burrow_app::port::presenter::Presenter;
use burrow_domain::{Computer, ComputerId, Nearby, Notice, PortNumber, Timestamp};

use crate::PATIENCE;

mod airdrop;
mod clipboard;
mod input;
mod network;
mod remote;
mod remote_desktop;
mod remote_screen;
mod shown_certificate;
mod store;
mod transport;
mod updates;

pub use airdrop::FakeAirDrop;
pub use clipboard::FakeClipboard;
pub use input::{FakeInputCapture, FakeInputEmulation};
pub use network::FakeNetwork;
pub use remote::{FakeCommands, FakeRemote, SshNetwork};
pub use remote_desktop::FakeRemoteDesktop;
pub use remote_screen::FakeRemoteScreen;
pub use shown_certificate::FakeShownCertificate;
pub use store::{FakeStore, MemoryFolder};
pub use transport::{FakeTransport, Wire};
pub use updates::FakeUpdates;

/// What a fake keeps, and the signal that it changed.
struct Observed<T> {
    record: Mutex<T>,
    changed: Condvar,
}

impl<T: Default> Observed<T> {
    fn new() -> Arc<Self> {
        Self::keeping(T::default())
    }
}

impl<T> Observed<T> {
    fn keeping(record: T) -> Arc<Self> {
        Arc::new(Self {
            record: Mutex::new(record),
            changed: Condvar::new(),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, T> {
        lock(&self.record)
    }

    fn change<R>(&self, change: impl FnOnce(&mut T) -> R) -> R {
        let result = change(&mut self.lock());
        self.changed.notify_all();
        result
    }

    /// Waits, at most `PATIENCE`, until `ready` accepts what is kept. Panics saying `what` when it never does.
    fn wait_until(&self, what: &str, ready: impl Fn(&T) -> bool) {
        let (_kept, timeout) = self
            .changed
            .wait_timeout_while(self.lock(), PATIENCE, |kept| !ready(kept))
            .unwrap_or_else(PoisonError::into_inner);
        assert!(!timeout.timed_out(), "{what} never happened");
    }
}

/// The air a set of `FakeDiscovery` share: who is on it, and the addresses handed out.
struct Air {
    on_air: Vec<OnAir>,
    next_host: u8,
}

struct OnAir {
    nearby: Nearby,
    sink: Sink<Event>,
}

/// A `Discovery` on a `NearbyNetwork`: every computer that starts is heard by the others on the same network, and
/// is lost when it stops, as with mDNS.
pub struct FakeDiscovery {
    air: Arc<Mutex<Air>>,
    started: Sender<Computer>,
    on_air_as: Option<ComputerId>,
    refusal: Option<discovery::Error>,
}

/// The test's side of the air: the computers that start, and computers to hear or lose.
pub struct NearbyNetwork {
    air: Arc<Mutex<Air>>,
    started_tx: Sender<Computer>,
    started: Receiver<Computer>,
}

pub fn fake_discovery() -> (FakeDiscovery, NearbyNetwork) {
    let network = NearbyNetwork::new();
    let discovery = network.join();
    (discovery, network)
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
        port: PortNumber,
        sink: Sink<Event>,
    ) -> Result<(), discovery::Error> {
        if let Some(error) = self.refusal.clone() {
            return Err(error);
        }
        self.stop();
        {
            let mut air = lock(&self.air);
            let host = air.next_host;
            air.next_host = host.wrapping_add(1);
            let this_nearby = Nearby {
                computer: this_computer.clone(),
                addresses: vec![SocketAddr::from((
                    Ipv4Addr::new(192, 168, 0, host),
                    port.get(),
                ))],
            };
            for other in &air.on_air {
                other.sink.send(Event::Heard(this_nearby.clone()));
                sink.send(Event::Heard(other.nearby.clone()));
            }
            air.on_air.push(OnAir {
                nearby: this_nearby,
                sink,
            });
        }
        self.on_air_as = Some(this_computer.id.clone());
        // The test may have stopped listening; then nobody needs to know.
        let _ = self.started.send(this_computer.clone());
        Ok(())
    }

    fn stop(&mut self) {
        let Some(id) = self.on_air_as.take() else {
            return;
        };
        let mut air = lock(&self.air);
        air.on_air.retain(|on_air| on_air.nearby.computer.id != id);
        for other in &air.on_air {
            other.sink.send(Event::Gone(id.clone()));
        }
    }
}

impl NearbyNetwork {
    pub fn new() -> Self {
        let (started_tx, started) = mpsc::channel();
        Self {
            air: Arc::new(Mutex::new(Air {
                on_air: Vec::new(),
                next_host: 10,
            })),
            started_tx,
            started,
        }
    }

    /// Another computer on this network, not started.
    pub fn join(&self) -> FakeDiscovery {
        FakeDiscovery {
            air: Arc::clone(&self.air),
            started: self.started_tx.clone(),
            on_air_as: None,
            refusal: None,
        }
    }

    /// Waits until a computer starts discovery, and returns the computer it told the network about.
    pub fn wait_until_started(&self) -> Computer {
        self.started
            .recv_timeout(PATIENCE)
            .expect("the core starts discovery when it starts")
    }

    /// Every computer on the air hears `nearby`.
    pub fn hear(&self, nearby: &Nearby) {
        for on_air in &lock(&self.air).on_air {
            on_air.sink.send(Event::Heard(nearby.clone()));
        }
    }

    /// Every computer on the air hears `id` go.
    pub fn lose(&self, id: &ComputerId) {
        for on_air in &lock(&self.air).on_air {
            on_air.sink.send(Event::Gone(id.clone()));
        }
    }

    pub fn is_on_air(&self, id: &ComputerId) -> bool {
        lock(&self.air)
            .on_air
            .iter()
            .any(|on_air| on_air.nearby.computer.id == *id)
    }
}

impl Default for NearbyNetwork {
    fn default() -> Self {
        Self::new()
    }
}

/// A `Presenter` that keeps every snapshot it was given.
#[derive(Clone, Default)]
pub struct RecordingPresenter {
    record: Arc<Record>,
}

/// The snapshots, and the signal that one more arrived.
#[derive(Default)]
struct Record {
    snapshots: Mutex<Vec<Snapshot>>,
    arrived: Condvar,
    brought_forward: AtomicUsize,
}

impl RecordingPresenter {
    pub fn last(&self) -> Option<Snapshot> {
        lock(&self.record.snapshots).last().cloned()
    }

    pub fn count(&self) -> usize {
        lock(&self.record.snapshots).len()
    }

    /// How often the window was brought forward.
    pub fn brought_forward(&self) -> usize {
        self.record.brought_forward.load(Ordering::Relaxed)
    }

    /// Waits, at most `PATIENCE`, for a snapshot that `ready` accepts, and returns it. Panics saying `what` when none
    /// comes. A snapshot already given counts.
    pub fn wait_for(&self, what: &str, ready: impl Fn(&Snapshot) -> bool) -> Snapshot {
        self.wait_for_after(0, what, ready)
    }

    /// Whether any snapshot given so far shows what `shown` accepts: what a refused step must never have brought.
    pub fn ever(&self, shown: impl Fn(&Snapshot) -> bool) -> bool {
        lock(&self.record.snapshots).iter().any(shown)
    }

    /// Like `wait_for`, among the snapshots given after the first `seen` only: take `count()` before a step to wait
    /// for what the step brought.
    pub fn wait_for_after(
        &self,
        seen: usize,
        what: &str,
        ready: impl Fn(&Snapshot) -> bool,
    ) -> Snapshot {
        let snapshots = lock(&self.record.snapshots);
        let (snapshots, _) = self
            .record
            .arrived
            .wait_timeout_while(snapshots, PATIENCE, |snapshots| {
                !snapshots.iter().skip(seen).any(&ready)
            })
            .unwrap_or_else(PoisonError::into_inner);
        snapshots
            .iter()
            .skip(seen)
            .find(|snapshot| ready(snapshot))
            .cloned()
            .unwrap_or_else(|| panic!("no snapshot showed {what}"))
    }
}

impl Presenter for RecordingPresenter {
    fn present(&mut self, snapshot: Snapshot) {
        lock(&self.record.snapshots).push(snapshot);
        self.record.arrived.notify_all();
    }

    fn bring_forward(&mut self) {
        self.record.brought_forward.fetch_add(1, Ordering::Relaxed);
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
