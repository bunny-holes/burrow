//! The Discovery port over mdns-sd: one daemon thread of its own, and one thread here that turns what it finds
//! into port events.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::discovery::{self, Discovery, Event};
use burrow_domain::{Computer, ComputerId, PortNumber};
use mdns_sd::{Receiver, ResolvedService, ScopedIp, ServiceDaemon, ServiceEvent, ServiceInfo};

use crate::record::{self, Claim, SERVICE_TYPE};

/// How long to wait for the daemon to send its goodbye and end.
const SHUTDOWN_PATIENCE: Duration = Duration::from_secs(1);

/// Where the listening thread sends what it hears. Emptied on stop, so nothing is sent after it.
type SharedSink = Arc<Mutex<Option<Sink<Event>>>>;

/// The Discovery port over mdns-sd, which runs its own thread: no async runtime. Each start makes a daemon; stop
/// shuts it down, which sends the goodbye that takes this computer off the others' shelves at once.
pub struct MdnsDiscovery {
    running: Option<Running>,
}

struct Running {
    daemon: ServiceDaemon,
    sink: SharedSink,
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
        shut_down(&running.daemon);
    }
}

impl Drop for MdnsDiscovery {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Running {
    fn begin(
        this_computer: &Computer,
        port: PortNumber,
        sink: Sink<Event>,
    ) -> Result<Self, discovery::Error> {
        let daemon = ServiceDaemon::new().map_err(failed)?;
        match tell_and_listen(&daemon, this_computer, port, sink) {
            Ok(sink) => Ok(Self { daemon, sink }),
            Err(error) => {
                shut_down(&daemon);
                Err(error)
            }
        }
    }
}

fn tell_and_listen(
    daemon: &ServiceDaemon,
    this_computer: &Computer,
    port: PortNumber,
    sink: Sink<Event>,
) -> Result<SharedSink, discovery::Error> {
    daemon
        .register(service_info(this_computer, port).map_err(failed)?)
        .map_err(failed)?;
    tracing::info!(
        instance = record::label(&this_computer.id),
        port = port.get(),
        "telling computers nearby about this one"
    );
    let events = daemon.browse(SERVICE_TYPE).map_err(failed)?;
    tracing::info!("looking for computers nearby");
    let sink: SharedSink = Arc::new(Mutex::new(Some(sink)));
    let listening = Arc::clone(&sink);
    thread::Builder::new()
        .name("burrow-discovery".to_owned())
        .spawn(move || listen(&events, &listening))
        .map_err(failed)?;
    Ok(sink)
}

fn service_info(this_computer: &Computer, port: PortNumber) -> Result<ServiceInfo, mdns_sd::Error> {
    let label = record::label(&this_computer.id);
    // No address: `enable_addr_auto` makes mdns-sd fill in the host's own, and keep them current.
    Ok(ServiceInfo::new(
        SERVICE_TYPE,
        label,
        &format!("{label}.local."),
        (),
        port.get(),
        &record::txt(this_computer)[..],
    )?
    .enable_addr_auto())
}

/// Runs until the daemon ends and closes `events`. The service names it keeps are what lets a goodbye, which
/// names only the service, be told as the computer that went.
fn listen(events: &Receiver<ServiceEvent>, sink: &SharedSink) {
    let mut heard: HashMap<String, ComputerId> = HashMap::new();
    for event in events {
        match event {
            ServiceEvent::ServiceResolved(resolved) => hear(&resolved, &mut heard, sink),
            ServiceEvent::ServiceRemoved(_, fullname) => {
                if let Some(id) = heard.remove(&fullname) {
                    send(sink, Event::Gone(id));
                }
            }
            _ => {}
        }
    }
}

fn hear(resolved: &ResolvedService, heard: &mut HashMap<String, ComputerId>, sink: &SharedSink) {
    let Some(nearby) = record::nearby(claim_of(resolved)) else {
        // A claim may hold anything, so it is shown only as Debug.
        tracing::info!(fullname = ?resolved.get_fullname(), "a record nearby was left out: it had no valid id or port");
        return;
    };
    heard.insert(
        resolved.get_fullname().to_owned(),
        nearby.computer.id.clone(),
    );
    send(sink, Event::Heard(nearby));
}

fn claim_of(resolved: &ResolvedService) -> Claim<'_> {
    Claim {
        id: resolved.get_property_val_str("id"),
        name: resolved.get_property_val_str("name"),
        os: resolved.get_property_val_str("os"),
        port: resolved.get_port(),
        addresses: resolved
            .get_addresses()
            .iter()
            .map(ScopedIp::to_ip_addr)
            .collect(),
    }
}

fn send(sink: &SharedSink, event: Event) {
    if let Some(sink) = lock(sink).as_ref() {
        sink.send(event);
    }
}

/// Asks the daemon to end and waits for it, so the goodbye is sent before this returns.
fn shut_down(daemon: &ServiceDaemon) {
    match daemon.shutdown() {
        Ok(ended) => {
            if let Err(error) = ended.recv_timeout(SHUTDOWN_PATIENCE) {
                tracing::debug!(%error, "the mDNS daemon did not confirm it ended");
            }
        }
        Err(error) => tracing::debug!(%error, "the mDNS daemon could not be asked to end"),
    }
}

fn failed(error: impl Display) -> discovery::Error {
    discovery::Error::Failed(error.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use burrow_domain::{ComputerName, Os};

    use super::*;

    #[test]
    fn the_longest_id_and_name_make_a_service_mdns_accepts() {
        let this_computer = Computer {
            id: ComputerId::from_claim(&"a1b2".repeat(16))
                .expect("64 characters is the longest id"),
            name: ComputerName::from_claim(&"😀".repeat(63)).expect("emoji are visible"),
            os: Os::Other,
        };
        let port = PortNumber::new(24800).expect("a test port is not 0");
        let service =
            service_info(&this_computer, port).expect("mdns-sd accepts the longest service");

        let first_label = |name: &str| name.split('.').next().expect("a name has a label").len();
        assert!(first_label(service.get_fullname()) <= 63);
        assert!(first_label(service.get_hostname()) <= 63);
    }
}
