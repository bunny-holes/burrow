//! Two computers on this computer, with the real adapters: no window, they find each other over mDNS, dial over QUIC and
//! keep one connection. Records of other Burrows nearby, or of another test process, are heard too, so only the other
//! computer's fingerprint is looked for.

use std::thread::{self, JoinHandle};

use burrow_app::port::transport::KeyExchange;
use burrow_app::{Msg, Outbox, Ports, Sharing, Snapshot, State, mailbox, run};
use burrow_discovery::MdnsDiscovery;
use burrow_domain::{Computer, ComputerId, ComputerName, Fingerprint, Os};
use burrow_net::{Identity, QuicTransport};
use burrow_testkit::{
    FakeInputCapture, FakeInputEmulation, ManualClock, MemoryFolder, RecordingNotifier,
    RecordingPresenter,
};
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
        input_capture: Box::new(FakeInputCapture::new()),
        clipboard: Box::new(burrow_testkit::FakeClipboard::default()),
        airdrop: Box::new(burrow_testkit::FakeAirDrop::default()),
        remote_desktop: Box::new(burrow_testkit::FakeRemoteDesktop::default()),
        input_emulation: Box::new(FakeInputEmulation::new()),

        commands: Box::new(burrow_testkit::FakeCommands::default()),

        remote: Box::new(burrow_testkit::SshNetwork::new().remote()),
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
        self.wait_for_one_connection_to_after(0, other)
    }

    /// Among the snapshots given after the first `seen` only.
    fn wait_for_one_connection_to_after(&self, seen: usize, other: &Running) -> Snapshot {
        let peer = other.fingerprint;
        self.presenter.wait_for_after(
            seen,
            "one post-quantum connection, to the other computer",
            |snapshot| {
                // Others on the network, such as the other test's computers, may be connected too.
                let mut to_peer = snapshot
                    .connections
                    .iter()
                    .filter(|connection| connection.peer.fingerprint == peer);
                matches!(
                    (to_peer.next(), to_peer.next()),
                    (Some(connection), None) if connection.peer.key_exchange == KeyExchange::PostQuantum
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

#[test]
#[ignore = "needs mDNS and UDP on this computer's network"]
fn a_computer_that_stops_and_starts_again_is_connected_again() {
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime starts");
    let studio = start("studio", &runtime);
    let air = start("air", &runtime);
    let _ = studio.wait_for_one_connection_to(&air);
    let _ = air.wait_for_one_connection_to(&studio);
    let (studio_seen, air_seen) = (studio.presenter.count(), air.presenter.count());

    studio.outbox.send(Msg::StopSharing);

    let _ =
        studio
            .presenter
            .wait_for_after(studio_seen, "studio stopped, no connection", |snapshot| {
                snapshot.sharing == Sharing::Stopped && snapshot.connections.is_empty()
            });
    let _ = air
        .presenter
        .wait_for_after(air_seen, "no connection to studio", |snapshot| {
            snapshot
                .connections
                .iter()
                .all(|connection| connection.peer.fingerprint != studio.fingerprint)
        });
    let (studio_seen, air_seen) = (studio.presenter.count(), air.presenter.count());

    // The transport may take another port than before; mDNS tells air the new one.
    studio.outbox.send(Msg::StartSharing);

    let _ = studio.wait_for_one_connection_to_after(studio_seen, &air);
    let _ = air.wait_for_one_connection_to_after(air_seen, &studio);

    studio.quit();
    air.quit();
}
