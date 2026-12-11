//! The Discovery port over jeopseon's mDNS: an advertiser and a browser, which share one mDNS daemon and run threads of
//! their own, and one thread here that turns what the browser finds into port events.

use std::fmt::Display;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use burrow_app::port::Sink;
use burrow_app::port::discovery::{self, Discovery, Event};
use burrow_domain::{Computer, PortNumber};
use jeopseon::discovery::{self as mdns, Advertiser, Browser};

use crate::heard::Heard;
use crate::record;

/// Where the listening thread sends what it hears. Emptied on stop, so nothing is sent after it.
type SharedSink = Arc<Mutex<Option<Sink<Event>>>>;

/// The Discovery port over jeopseon's `discovery` module, which runs threads of its own: no async runtime. Each start
/// tells this computer and starts looking; stop takes it back, which sends the goodbye that takes this computer off the
/// others' shelves at once.
pub struct MdnsDiscovery {
    running: Option<Running>,
}

/// Its fields drop in order: the goodbye goes out, then the browser stops and closes its channel, which ends the
/// listening thread. The advertiser's drop waits until the goodbye is out, and the browser's, when nothing else in the
/// process uses the daemon the two share, until that daemon has ended.
struct Running {
    sink: SharedSink,
    _advertiser: Advertiser,
    _browser: Browser,
}

impl MdnsDiscovery {
    pub fn new() -> Self {
        Self { running: None }
    }
}

impl Default for MdnsDiscovery {
    fn default() -> Self {
        Self::new()
    }
}

impl Discovery for MdnsDiscovery {
    fn start(
        &mut self,
        this_computer: &Computer,
        port: PortNumber,
        sink: Sink<Event>,
    ) -> Result<(), discovery::Error> {
        self.stop();
        self.running = Some(Running::begin(this_computer, port, sink)?);
        Ok(())
    }

    fn stop(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        *lock(&running.sink) = None;
        drop(running);
    }
}

impl Drop for MdnsDiscovery {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Running {
    /// Tells computers nearby about this one, then looks for them. When a step fails, what was started is dropped,
    /// which takes it back.
    fn begin(
        this_computer: &Computer,
        port: PortNumber,
        sink: Sink<Event>,
    ) -> Result<Self, discovery::Error> {
        let service_type = record::service_type();
        let service = record::service(this_computer, port).map_err(failed)?;
        let advertiser = Advertiser::start(&service_type, &service).map_err(failed)?;
        tracing::info!(
            instance = %service.instance,
            port = port.get(),
            "telling computers nearby about this one"
        );
        let (browser, found) = Browser::start(&service_type).map_err(failed)?;
        tracing::info!("looking for computers nearby");
        let sink: SharedSink = Arc::new(Mutex::new(Some(sink)));
        let listening = Arc::clone(&sink);
        thread::Builder::new()
            .name("burrow-discovery".to_owned())
            .spawn(move || listen(&found, &listening))
            .map_err(failed)?;
        Ok(Self {
            sink,
            _advertiser: advertiser,
            _browser: browser,
        })
    }
}

/// Runs until the browser stops, which closes `found`.
fn listen(found: &Receiver<mdns::Event>, sink: &SharedSink) {
    let mut heard = Heard::default();
    for event in found {
        heard.tell(event, |event| send(sink, event));
    }
}

fn send(sink: &SharedSink, event: Event) {
    if let Some(sink) = lock(sink).as_ref() {
        sink.send(event);
    }
}

/// jeopseon tells no permission apart from a failure, so every error is a failure.
fn failed(error: impl Display) -> discovery::Error {
    discovery::Error::Failed(error.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
