//! The core loop with every port faked: it runs on its own thread as in the app, and the test plays the network.

use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::discovery;
use burrow_app::port::transport::{ConnectionId, Direction, Event, Transport};
use burrow_app::{DiscoveryStatus, ListeningStatus, Msg, Outbox, Ports, State, mailbox, run};
use burrow_domain::{Notice, NoticeKind, PortNumber, PortRange};
use burrow_testkit::build::{at, computer, fingerprint, id, nearby, waiting};
use burrow_testkit::{
    FakeDiscovery, FakeTransport, ManualClock, RecordingNotifier, RecordingPresenter, Wire,
    fake_discovery,
};

/// Long enough for any machine; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);

struct Fakes {
    presenter: RecordingPresenter,
    notifier: RecordingNotifier,
    clock: ManualClock,
}

fn ports(discovery: FakeDiscovery, transport: FakeTransport) -> (Ports, Fakes) {
    let fakes = Fakes {
        presenter: RecordingPresenter::default(),
        notifier: RecordingNotifier::default(),
        clock: ManualClock::default(),
    };
    let ports = Ports {
        discovery: Box::new(discovery),
        transport: Box::new(transport),
        presenter: Box::new(fakes.presenter.clone()),
        notifier: Box::new(fakes.notifier.clone()),
        clock: Box::new(fakes.clock.clone()),
    };
    (ports, fakes)
}

/// A computer of its own on `wire`, its core running on a thread.
struct Running {
    fakes: Fakes,
    outbox: Outbox,
    core: JoinHandle<()>,
}

fn run_on(wire: &Wire, key: &str, fingerprint_number: u8) -> Running {
    let (discovery, _network) = fake_discovery();
    let transport = wire.join(fingerprint(fingerprint_number));
    let (ports, fakes) = ports(discovery, transport);
    let (outbox, inbox) = mailbox();
    let state = State::new(computer(key, key), fingerprint(fingerprint_number));
    let core = thread::spawn(move || run(state, ports, &inbox));
    Running {
        fakes,
        outbox,
        core,
    }
}

impl Running {
    fn listening_on(&self) -> PortNumber {
        let snapshot = self
            .fakes
            .presenter
            .wait_for("the port it listens on", |snapshot| {
                matches!(snapshot.listening, ListeningStatus::On(_))
            });
        match snapshot.listening {
            ListeningStatus::On(port) => port,
            other => panic!("not listening: {other:?}"),
        }
    }

    fn quit(self) {
        self.outbox.send(Msg::Quit);
        self.core.join().expect("the core loop ends on Quit");
    }
}

fn port(number: u16) -> PortNumber {
    PortNumber::new(number).expect("a test port is not 0")
}

#[test]
fn the_loop_puts_what_it_hears_on_the_shelf_and_leaves_the_network_on_quit() {
    let (discovery, network) = fake_discovery();
    let (ports, fakes) = ports(discovery, Wire::new().join(fingerprint(5)));
    let (outbox, inbox) = mailbox();
    let core = thread::spawn(move || {
        run(
            State::new(computer("studio", "studio-mac"), fingerprint(5)),
            ports,
            &inbox,
        );
    });

    assert_eq!(
        network.wait_until_started(),
        computer("studio", "studio-mac")
    );
    fakes.clock.set(at(60));
    network.hear(&nearby("air", "air-13"));
    outbox.send(Msg::Quit);
    core.join().expect("the core loop ends on Quit");

    let snapshot = fakes
        .presenter
        .last()
        .expect("the screen was given a snapshot");
    assert_eq!(snapshot.shelf, [waiting("air", "air-13")]);
    let found = Notice {
        kind: NoticeKind::FoundNearby,
        computer: computer("air", "air-13"),
    };
    assert_eq!(fakes.notifier.notices(), [found]);
    assert!(!network.is_on_air(&id("studio")));
}

#[test]
fn a_refused_start_reaches_the_screen_before_anything_else() {
    let error = discovery::Error::PermissionNeeded("Local Network".to_owned());
    let (discovery, _network) = fake_discovery();
    let (ports, fakes) = ports(
        discovery.refusing(error.clone()),
        Wire::new().join(fingerprint(5)),
    );
    let (outbox, inbox) = mailbox();
    outbox.send(Msg::Quit);
    run(
        State::new(computer("studio", "studio-mac"), fingerprint(5)),
        ports,
        &inbox,
    );

    let snapshot = fakes
        .presenter
        .last()
        .expect("the screen was given a snapshot");
    assert_eq!(snapshot.discovery, DiscoveryStatus::Failed(error));
}

#[test]
fn two_computers_on_one_wire_listen_on_ports_of_their_own() {
    let wire = Wire::new();
    let first = run_on(&wire, "studio", 1);
    assert_eq!(first.listening_on(), port(24800));
    let second = run_on(&wire, "air", 2);
    assert_eq!(second.listening_on(), port(24801));

    first.quit();
    second.quit();
}

#[test]
fn a_computer_that_dials_twice_is_kept_on_one_connection() {
    let wire = Wire::new();
    let studio = run_on(&wire, "studio", 5);
    let studio_port = studio.listening_on();

    // A stranger with the larger fingerprint, played by the test.
    let mut stranger = wire.join(fingerprint(8));
    let (events, heard) = mpsc::channel();
    let sink = Sink::new(move |event| {
        // The test may be over by the time the last one comes.
        let _ = events.send(event);
    });
    stranger
        .start(PortRange::AUTO, sink)
        .expect("a port is free for the stranger too");
    let address = std::net::SocketAddr::new([192, 168, 0, 40].into(), studio_port.get());
    stranger.connect(address);
    stranger.connect(address);

    let mut stood = Vec::new();
    let mut closed = None;
    while closed.is_none() {
        match heard
            .recv_timeout(PATIENCE)
            .expect("the stranger hears the close")
        {
            Event::Connected {
                connection,
                direction,
                ..
            } => {
                assert_eq!(direction, Direction::Dialed);
                stood.push(connection);
            }
            Event::Closed { connection } => closed = Some(connection),
            Event::Unreachable { .. } => panic!("the studio listens"),
        }
    }
    assert_eq!(stood.len(), 2, "both dials stood before one was let go");
    assert_eq!(closed, stood.get(1).copied(), "the second one is let go");
    assert_eq!(stood, [ConnectionId::new(0), ConnectionId::new(1)]);

    let snapshot = studio
        .fakes
        .presenter
        .wait_for("the one connection", |snapshot| {
            snapshot.connections.len() == 1
        });
    assert_eq!(snapshot.connections[0].peer.fingerprint, fingerprint(8));
    let last = studio.fakes.presenter.last().expect("a snapshot was given");
    assert_eq!(last.connections.len(), 1);
    studio.quit();
}
