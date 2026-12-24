//! Two computers on this computer, with the real adapters: no window, they find each other over mDNS, dial over QUIC,
//! keep one connection and pair with the code one of them shows. Records of other Burrows nearby, or of another test
//! process, are heard too, so only the other computer's fingerprint is looked for.

use std::thread::{self, JoinHandle};

use burrow_app::port::transport::KeyExchange;
use burrow_app::{
    ComputerStatus, Ending, Msg, Outbox, Ports, Sharing, Snapshot, State, mailbox, run,
};
use burrow_discovery::MdnsDiscovery;
use burrow_domain::{Cell, Computer, ComputerId, ComputerName, Fingerprint, Os, PairingCode};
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
    core: JoinHandle<Ending>,
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime starts")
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
        network: Box::new(burrow_testkit::FakeNetwork::default()),
        discovery: Box::new(MdnsDiscovery::new()),
        transport: Box::new(QuicTransport::new(identity, runtime.handle().clone())),
        presenter: Box::new(presenter.clone()),
        notifier: Box::new(RecordingNotifier::default()),
        store: Box::new(MemoryFolder::at_home().open()),
        input_capture: Box::new(FakeInputCapture::new()),
        clipboard: Box::new(burrow_testkit::FakeClipboard::default()),
        airdrop: Box::new(burrow_testkit::FakeAirDrop::default()),
        remote_desktop: Box::new(burrow_testkit::FakeRemoteDesktop::default()),
        shown_certificate: Box::new(burrow_testkit::FakeShownCertificate::default()),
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

    fn id(&self) -> ComputerId {
        ComputerId::from_fingerprint(self.fingerprint)
    }

    /// Waits until this desk has the other computer in a state `of` takes for an answer.
    fn wait_for_card_of<T>(
        &self,
        other: &Running,
        what: &str,
        of: impl Fn(ComputerStatus) -> Option<T>,
    ) -> T {
        let id = other.id();
        let card = |snapshot: &Snapshot| {
            let on_desk = snapshot.desk.iter().find(|card| card.computer.id == id)?;
            of(on_desk.status)
        };
        let shown = self
            .presenter
            .wait_for(what, |snapshot| card(snapshot).is_some());
        card(&shown).expect("the snapshot was waited for with this card")
    }

    /// The user types `code` for the other computer, which asks.
    fn type_code_of(&self, other: &Running, code: PairingCode) {
        self.outbox.send(Msg::EnterPairingCode {
            computer: other.id(),
            code,
            replacing: None,
        });
    }

    fn quit(self) {
        self.outbox.send(Msg::Quit);
        self.core.join().expect("the core loop ends on Quit");
    }
}

#[test]
#[ignore = "needs mDNS and UDP on this computer's network"]
fn two_computers_nearby_find_each_other_and_keep_one_connection() {
    let runtime = runtime();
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
    let runtime = runtime();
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

#[test]
#[ignore = "needs mDNS and UDP on this computer's network"]
fn the_code_one_shows_pairs_the_two_once_it_is_typed_on_the_other() {
    let runtime = runtime();
    let studio = start("studio", &runtime);
    let air = start("air", &runtime);
    let _ = studio.wait_for_one_connection_to(&air);
    let _ = air.wait_for_one_connection_to(&studio);

    // Air may have dialed studio before studio heard of it, and only a card on the shelf can be placed.
    let _ = studio.presenter.wait_for("air on the shelf", |snapshot| {
        let mut shelf = snapshot.shelf.iter();
        shelf.any(|card| card.nearby.computer.id == air.id())
    });
    studio.outbox.send(Msg::Place {
        computer: air.id(),
        cell: Cell::new(3, 1).expect("on the board"),
    });
    let code = studio.wait_for_card_of(&air, "the code on air's card", |status| match status {
        ComputerStatus::Waiting(code) => Some(code),
        _ => None,
    });
    let asked = |wrong| {
        move |snapshot: &Snapshot| {
            let ask = snapshot.pairing.as_ref();
            ask.is_some_and(|ask| ask.wrong == wrong)
        }
    };
    let _ = air.presenter.wait_for("studio asks", asked(0));

    // A wrong one pairs nothing, and the next is checked all the same.
    let wrong = [0, 1]
        .map(|number| PairingCode::from_random([0, 0, 0, number]))
        .into_iter()
        .find(|other| *other != code)
        .expect("two codes are not both the right one");
    air.type_code_of(&studio, wrong);
    let _ = air.presenter.wait_for("one wrong code", asked(1));
    air.type_code_of(&studio, code);

    let connected = |status| (status == ComputerStatus::Connected).then_some(());
    studio.wait_for_card_of(&air, "air paired", connected);
    air.wait_for_card_of(&studio, "studio paired", connected);

    studio.quit();
    air.quit();
}
