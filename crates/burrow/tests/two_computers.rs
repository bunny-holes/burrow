//! Two computers on this computer, with the real adapters: no window, they find each other over mDNS, dial over QUIC and
//! keep one connection. Records of other Burrows nearby, or of another test process, are heard too, so only the other
//! computer's fingerprint is looked for.

use std::thread::{self, JoinHandle};

use burrow_app::port::transport::KeyExchange;
use burrow_app::{Msg, Outbox, Ports, Snapshot, State, mailbox, run};
use burrow_discovery::MdnsDiscovery;
use burrow_domain::{Computer, ComputerId, ComputerName, Fingerprint, Os};
use burrow_net::{Identity, QuicTransport};
use burrow_testkit::{ManualClock, MemoryFolder, RecordingNotifier, RecordingPresenter};
use tokio::runtime::{Builder, Runtime};

/// A computer with its core running on a thread.
struct Running {
    fingerprint: Fingerprint,
    presenter: RecordingPresenter,
    outbox: Outbox,
    core: JoinHandle<()>,
}

fn start(name: &str, runtime: &Runtime) -> Running {
    let identity = Identity::generate().expect("an identity is made");
    let fingerprint = identity.fingerprint();
    let computer = Computer {
        id: ComputerId::from_fingerprint(fingerprint),
        name: ComputerName::from_claim(name).expect("a test name is not empty"),
        os: Os::Other,
    };
    let presenter = RecordingPresenter::default();
    let ports = Ports {
        discovery: Box::new(MdnsDiscovery::new()),
        transport: Box::new(QuicTransport::new(identity, runtime.handle().clone())),
        presenter: Box::new(presenter.clone()),
        notifier: Box::new(RecordingNotifier::default()),
        store: Box::new(MemoryFolder::new().open()),
        clock: Box::new(ManualClock::default()),
    };
    let (outbox, inbox) = mailbox();
    let core = thread::spawn(move || run(State::new(computer, fingerprint), ports, &inbox));
    Running {
        fingerprint,
        presenter,
        outbox,
        core,
    }
}

impl Running {
    fn wait_for_one_connection_to(&self, other: &Running) -> Snapshot {
        let peer = other.fingerprint;
        self.presenter.wait_for(
            "one post-quantum connection, to the other computer",
            |snapshot| {
                matches!(
                    snapshot.connections.as_slice(),
                    [connection]
                        if connection.peer.fingerprint == peer
                            && connection.peer.key_exchange == KeyExchange::PostQuantum
                )
            },
        )
    }

    fn quit(self) {
        self.outbox.send(Msg::Quit);
        self.core.join().expect("the core loop ends on Quit");
    }
}

#[test]
#[ignore = "needs mDNS and UDP on this computer's network"]
fn two_computers_nearby_find_each_other_and_keep_one_connection() {
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime starts");
    let studio = start("studio", &runtime);
    let air = start("air", &runtime);

    let _ = studio.wait_for_one_connection_to(&air);
    let _ = air.wait_for_one_connection_to(&studio);

    studio.quit();
    air.quit();
}
