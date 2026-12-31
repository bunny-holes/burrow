//! The core loop with every port faked: it runs on its own thread as in the app, and the test plays the network.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::airdrop::Visibility;
use burrow_app::port::commands::{Answer, Command};
use burrow_app::port::discovery::Discovery;
use burrow_app::port::remote::Host;
use burrow_app::port::store::Store;
use burrow_app::port::transport::{Callers, ConnectionId, Direction, Event, Message, Transport};
use burrow_app::port::{discovery, input_capture, input_emulation};
use burrow_app::{
    ComputerStatus, Disagreement, DiscoveryStatus, Ending, InControl, ListeningStatus, Msg, Outbox,
    Ports, RemoteDesktopThere, Sharing, Snapshot, State, Toast, mailbox, run,
};
use burrow_domain::{
    Along, Arranger, Button, Cell, Computer, ComputerId, Copied, Edge, Gesture, GesturePhase,
    Input, KeptPlaces, KeyCode, Nearby, Notice, NoticeKind, Placed, PortNumber, PortRange, Press,
    RemoteDesktopStatus, Timestamp, WindowFocus,
};
use burrow_testkit::build::{
    at, computer, computer_with_fingerprint, fingerprint, id, nearby, network, port, waiting,
};
use burrow_testkit::{
    FakeAirDrop, FakeClipboard, FakeCommands, FakeDiscovery, FakeInputCapture, FakeInputEmulation,
    FakeNetwork, FakeRemoteDesktop, FakeTransport, ManualClock, MemoryFolder, NearbyNetwork,
    RecordingNotifier, RecordingPresenter, SshNetwork, Wire, fake_discovery,
};

/// Long enough for any machine; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);

struct Fakes {
    network: FakeNetwork,
    /// The terminal of this computer: `burrow key`, `burrow trust`, `burrow pair --ssh`, and what SSH relays.
    commands: FakeCommands,
    clipboard: FakeClipboard,
    presenter: RecordingPresenter,
    notifier: RecordingNotifier,
    input_capture: FakeInputCapture,
    input_emulation: FakeInputEmulation,
    clock: ManualClock,
}

fn ports(discovery: FakeDiscovery, transport: FakeTransport) -> (Ports, Fakes) {
    ports_kept_in(discovery, transport, &MemoryFolder::at_home())
}

fn ports_kept_in(
    discovery: FakeDiscovery,
    transport: FakeTransport,
    folder: &MemoryFolder,
) -> (Ports, Fakes) {
    ports_reaching(discovery, transport, folder, &SshNetwork::new())
}

/// Like `ports_kept_in`, reaching the hosts of `ssh` over SSH.
fn ports_reaching(
    discovery: FakeDiscovery,
    transport: FakeTransport,
    folder: &MemoryFolder,
    ssh: &SshNetwork,
) -> (Ports, Fakes) {
    let fakes = Fakes {
        network: FakeNetwork::default(),
        commands: FakeCommands::default(),
        clipboard: FakeClipboard::default(),
        presenter: RecordingPresenter::default(),
        notifier: RecordingNotifier::default(),
        input_capture: FakeInputCapture::new(),
        input_emulation: FakeInputEmulation::new(),
        clock: ManualClock::default(),
    };
    let ports = Ports {
        network: Box::new(fakes.network.clone()),
        discovery: Box::new(discovery),
        transport: Box::new(transport),
        presenter: Box::new(fakes.presenter.clone()),
        notifier: Box::new(fakes.notifier.clone()),
        store: Box::new(folder.open()),
        input_capture: Box::new(fakes.input_capture.clone()),
        clipboard: Box::new(fakes.clipboard.clone()),
        updates: Box::new(burrow_testkit::FakeUpdates::default()),
        airdrop: Box::new(FakeAirDrop::default()),
        remote_desktop: Box::new(FakeRemoteDesktop::default()),
        shown_certificate: Box::new(burrow_testkit::FakeShownCertificate::default()),
        input_emulation: Box::new(fakes.input_emulation.clone()),
        commands: Box::new(fakes.commands.clone()),
        remote: Box::new(ssh.remote()),
        clock: Box::new(fakes.clock.clone()),
    };
    (ports, fakes)
}

/// A computer of its own on `wire`, its core running on a thread.
struct Running {
    fakes: Fakes,
    outbox: Outbox,
    core: JoinHandle<Ending>,
}

fn run_on(wire: &Wire, key: &str, fingerprint_number: u8) -> Running {
    run_on_network(wire, &NearbyNetwork::new(), key, fingerprint_number)
}

/// Like `run_on`, and on `network` too: the computers on one network hear each other.
fn run_on_network(
    wire: &Wire,
    network: &NearbyNetwork,
    key: &str,
    fingerprint_number: u8,
) -> Running {
    run_kept_in(
        wire,
        network,
        key,
        fingerprint_number,
        &MemoryFolder::at_home(),
    )
}

/// Like `run_on_network`, with `desk` kept by an earlier start: whoever is on it is trusted. It is a desk of before there
/// were places, so it opens on the first network.
fn run_with_desk(
    wire: &Wire,
    network: &NearbyNetwork,
    key: &str,
    fingerprint_number: u8,
    desk: &[Placed],
) -> Running {
    run_kept_in(wire, network, key, fingerprint_number, &kept(desk))
}

/// A folder in which an earlier start kept `desk`.
fn kept(desk: &[Placed]) -> MemoryFolder {
    let folder = MemoryFolder::new();
    let places = KeptPlaces {
        desk_without_a_place: desk.to_vec(),
        ..KeptPlaces::default()
    };
    folder
        .open()
        .keep_places(&places)
        .expect("the folder takes a desk");
    folder
}

fn run_kept_in(
    wire: &Wire,
    network: &NearbyNetwork,
    key: &str,
    fingerprint_number: u8,
    folder: &MemoryFolder,
) -> Running {
    run_reaching(
        wire,
        network,
        key,
        fingerprint_number,
        folder,
        &SshNetwork::new(),
    )
}

/// Like `run_kept_in`, reaching the hosts of `ssh` over SSH.
fn run_reaching(
    wire: &Wire,
    network: &NearbyNetwork,
    key: &str,
    fingerprint_number: u8,
    folder: &MemoryFolder,
    ssh: &SshNetwork,
) -> Running {
    let discovery = network.join();
    let transport = wire.join(fingerprint(fingerprint_number));
    let (ports, fakes) = ports_reaching(discovery, transport, folder, ssh);
    let (outbox, inbox) = mailbox();
    let state = State::new(
        computer_with_fingerprint(fingerprint_number, key),
        fingerprint(fingerprint_number),
    );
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
    fakes
        .presenter
        .wait_for("air on the shelf", |snapshot| !snapshot.shelf.is_empty());
    // What was found is told three seconds later, with whatever comes next.
    fakes.clock.set(at(63));
    outbox.send(Msg::WindowFocus(WindowFocus::Inactive));
    outbox.send(Msg::Quit);
    core.join().expect("the core loop ends on Quit");

    let snapshot = fakes
        .presenter
        .last()
        .expect("the screen was given a snapshot");
    assert_eq!(snapshot.shelf, [waiting("air", "air-13")]);
    let found = Notice::of(NoticeKind::FoundNearby, computer("air", "air-13"));
    assert_eq!(fakes.notifier.notices(), [found]);
    assert!(!network.is_on_air(&id("studio")));
}

#[test]
fn the_loop_says_how_it_ended() {
    for (msg, ending) in [
        (Msg::Quit, Ending::Quit),
        (Msg::StartAgain, Ending::StartAgain),
    ] {
        let (discovery, _network) = fake_discovery();
        let (ports, _fakes) = ports(discovery, Wire::new().join(fingerprint(5)));
        let (outbox, inbox) = mailbox();
        outbox.send(msg);

        let state = State::new(computer("studio", "studio-mac"), fingerprint(5));
        assert_eq!(run(state, ports, &inbox), ending);
    }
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
    outbox.send(Msg::NetworkSettled(Some(network(1))));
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

/// A snapshot that shows exactly one connection, to the computer with fingerprint `peer`.
fn one_connection_to(peer: u8) -> impl Fn(&Snapshot) -> bool {
    move |snapshot| {
        matches!(
            snapshot.connections.as_slice(),
            [connection] if connection.peer.fingerprint == fingerprint(peer)
        )
    }
}

/// The port the computer `computer` waits on, as the shelf in `snapshot` has it: the port of its first address.
fn port_on_shelf(snapshot: &Snapshot, computer: &ComputerId) -> Option<PortNumber> {
    snapshot
        .shelf
        .iter()
        .find(|on_shelf| &on_shelf.nearby.computer.id == computer)
        .and_then(|on_shelf| on_shelf.nearby.addresses.first())
        .and_then(|address| PortNumber::new(address.port()))
}

#[test]
fn computers_on_one_network_find_each_other_on_the_ports_they_listen_on() {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_on_network(&wire, &network, "studio", 1);
    let air = run_on_network(&wire, &network, "air", 2);
    // Which of the two takes the first port of the range is a race; each is found on the one it took.
    let (studio_port, air_port) = (studio.listening_on(), air.listening_on());
    let (studio_id, air_id) = (
        ComputerId::from_fingerprint(fingerprint(1)),
        ComputerId::from_fingerprint(fingerprint(2)),
    );

    let heard_by_studio = studio
        .fakes
        .presenter
        .wait_for("air on the shelf", |snapshot| {
            port_on_shelf(snapshot, &air_id).is_some()
        });
    let heard_by_air = air
        .fakes
        .presenter
        .wait_for("studio on the shelf", |snapshot| {
            port_on_shelf(snapshot, &studio_id).is_some()
        });

    assert_eq!(port_on_shelf(&heard_by_studio, &air_id), Some(air_port));
    assert_eq!(port_on_shelf(&heard_by_air, &studio_id), Some(studio_port));

    studio.quit();
    air.quit();
}

#[test]
fn computers_found_nearby_dial_each_other_and_keep_one_connection() {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_on_network(&wire, &network, "studio", 1);
    let air = run_on_network(&wire, &network, "air", 2);

    // Which core takes which port, and who dials first, is a race. Both may dial; one connection is what is kept.
    let _ = studio
        .fakes
        .presenter
        .wait_for("one connection, to air", one_connection_to(2));
    let _ = air
        .fakes
        .presenter
        .wait_for("one connection, to studio", one_connection_to(1));

    studio.quit();
    air.quit();
}

#[test]
fn a_computer_that_dials_twice_is_kept_on_the_second_connection() {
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
        .start(PortRange::AUTO, Callers::Everyone, sink)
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
            Event::RoundTrip { .. }
            | Event::Received { .. }
            | Event::CodeChecked { .. }
            | Event::ClipboardReceived { .. }
            | Event::WifiChecked { .. } => {}
        }
    }
    assert_eq!(stood.len(), 2, "both dials stood before one was let go");
    assert_eq!(closed, stood.first().copied(), "the first one is let go");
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

#[test]
fn a_desk_kept_by_an_earlier_start_is_on_the_screen() {
    let air = computer("air", "air-13");
    let folder = kept(&[
        Placed {
            computer: computer("studio", "studio-mac"),
            cell: Cell::MIDDLE,
            arranger: Arranger::ThisComputer,
        },
        Placed {
            computer: air.clone(),
            cell: Cell::new(3, 1).expect("a test cell is on the board"),
            arranger: Arranger::ThisComputer,
        },
    ]);
    let (discovery, _network) = fake_discovery();
    let (ports, fakes) = ports_kept_in(discovery, Wire::new().join(fingerprint(5)), &folder);
    let (outbox, inbox) = mailbox();
    let core = thread::spawn(move || {
        run(
            State::new(computer("studio", "studio-mac"), fingerprint(5)),
            ports,
            &inbox,
        );
    });

    let _ = fakes
        .presenter
        .wait_for("air on the desk, offline", |snapshot| {
            snapshot
                .desk
                .iter()
                .any(|on_desk| on_desk.computer == air && on_desk.status == ComputerStatus::Offline)
        });

    outbox.send(Msg::Quit);
    core.join().expect("the core loop ends on Quit");
}

#[test]
fn a_measured_round_trip_reaches_the_screen() {
    let air = computer_with_fingerprint(8, "air");
    let folder = kept(&[
        Placed {
            computer: computer("studio", "studio-mac"),
            cell: Cell::MIDDLE,
            arranger: Arranger::ThisComputer,
        },
        Placed {
            computer: air.clone(),
            cell: Cell::new(3, 1).expect("a test cell is on the board"),
            arranger: Arranger::ThisComputer,
        },
    ]);
    let wire = Wire::new();
    let (discovery, _network) = fake_discovery();
    let (ports, fakes) = ports_kept_in(discovery, wire.join(fingerprint(5)), &folder);
    let (outbox, inbox) = mailbox();
    let core = thread::spawn(move || {
        run(
            State::new(computer("studio", "studio-mac"), fingerprint(5)),
            ports,
            &inbox,
        );
    });
    let studio_port = match fakes
        .presenter
        .wait_for("the port it listens on", |snapshot| {
            matches!(snapshot.listening, ListeningStatus::On(_))
        })
        .listening
    {
        ListeningStatus::On(port) => port,
        other => panic!("not listening: {other:?}"),
    };

    // Air is played by the test, so that exactly one connection stands and the round trip cannot meet a connection that
    // is let go. It answers studio's `Pair` as a core that kept the same desk would.
    let mut stranger = wire.join(fingerprint(8));
    let (events, heard) = mpsc::channel();
    let sink = Sink::new(move |event| {
        // The test may be over by the time the last one comes.
        let _ = events.send(event);
    });
    stranger
        .start(PortRange::AUTO, Callers::Everyone, sink)
        .expect("a port is free for the stranger too");
    stranger.connect(std::net::SocketAddr::new(
        [192, 168, 0, 40].into(),
        studio_port.get(),
    ));
    let told = loop {
        if let Event::Received {
            connection,
            message: Message::Pair { .. },
        } = heard
            .recv_timeout(PATIENCE)
            .expect("studio tells air where it is")
        {
            break connection;
        }
    };
    stranger.send(told, Message::Accepted);
    let _ = fakes
        .presenter
        .wait_for("air connected on the desk", |snapshot| {
            snapshot.desk.iter().any(|on_desk| {
                on_desk.computer == air && on_desk.status == ComputerStatus::Connected
            })
        });
    wire.measure(Duration::from_millis(2));

    let shown = fakes.presenter.wait_for("air's round trip", |snapshot| {
        snapshot
            .desk
            .iter()
            .any(|on_desk| on_desk.round_trips == [Duration::from_millis(2)])
    });
    let on_desk = shown
        .desk
        .iter()
        .find(|on_desk| on_desk.computer == air)
        .expect("air is on the desk");
    assert_eq!(on_desk.round_trips, [Duration::from_millis(2)]);

    outbox.send(Msg::Quit);
    core.join().expect("the core loop ends on Quit");
}

/// Hears a computer in the moment it is stopped.
struct HearsLast(Option<Sink<discovery::Event>>);

impl Discovery for HearsLast {
    fn start(
        &mut self,
        _this_computer: &Computer,
        _port: PortNumber,
        sink: Sink<discovery::Event>,
    ) -> Result<(), discovery::Error> {
        self.0 = Some(sink);
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(sink) = self.0.take() {
            sink.send(discovery::Event::Heard(nearby("air", "air-13")));
        }
    }
}

/// Sharing is on again before the core reads what was told, and nobody would take it back: the port told of its run.
#[test]
fn what_a_port_told_before_it_stopped_is_not_taken_once_it_runs_again() {
    let (discovery, _nearby) = fake_discovery();
    let (mut ports, fakes) = ports(discovery, Wire::new().join(fingerprint(5)));
    ports.discovery = Box::new(HearsLast(None));
    let (outbox, inbox) = mailbox();
    for msg in [
        Msg::NetworkSettled(Some(network(1))),
        Msg::StopSharing,
        Msg::StartSharing,
    ] {
        outbox.send(msg);
    }
    let state = State::new(computer("studio", "studio-mac"), fingerprint(5));
    let core = thread::spawn(move || run(state, ports, &inbox));

    fakes.input_capture.wait_for_starts(2);
    outbox.send(Msg::Quit);
    core.join().expect("the core ends");

    let heard = |snapshot: &Snapshot| !snapshot.shelf.is_empty();
    assert!(!fakes.presenter.ever(heard));
}

#[test]
fn a_computer_that_stops_sharing_is_let_go_and_found_again_when_it_starts() {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_on_network(&wire, &network, "studio", 1);
    let air = run_on_network(&wire, &network, "air", 2);
    let _ = studio
        .fakes
        .presenter
        .wait_for("one connection, to air", one_connection_to(2));
    let _ = air
        .fakes
        .presenter
        .wait_for("one connection, to studio", one_connection_to(1));
    let (studio_seen, air_seen) = (studio.fakes.presenter.count(), air.fakes.presenter.count());

    studio.outbox.send(Msg::StopSharing);

    let stopped =
        studio
            .fakes
            .presenter
            .wait_for_after(studio_seen, "studio stopped", |snapshot| {
                snapshot.sharing == Sharing::Stopped
            });
    assert_eq!(stopped.connections, []);
    assert_eq!(stopped.shelf, []);
    assert_eq!(stopped.listening, ListeningStatus::Off);
    let studio_id = ComputerId::from_fingerprint(fingerprint(1));
    let _ = air.fakes.presenter.wait_for_after(
        air_seen,
        "studio let go and off the shelf",
        |snapshot| {
            snapshot.connections.is_empty()
                && snapshot
                    .shelf
                    .iter()
                    .all(|on_shelf| on_shelf.nearby.computer.id != studio_id)
        },
    );

    let (studio_seen, air_seen) = (studio.fakes.presenter.count(), air.fakes.presenter.count());
    studio.outbox.send(Msg::StartSharing);

    let _ = studio.fakes.presenter.wait_for_after(
        studio_seen,
        "one connection again, to air",
        one_connection_to(2),
    );
    let _ = air.fakes.presenter.wait_for_after(
        air_seen,
        "one connection again, to studio",
        one_connection_to(1),
    );

    studio.quit();
    air.quit();
}

/// Two paired computers through the loop: the one with Remote Desktop says it is off, and the other turns it on from its
/// desk. The first time that fails there and the desk says so; the second time the desk shows it on.
#[test]
fn remote_desktop_is_turned_on_from_the_other_desk() {
    let (wire, network) = (Wire::new(), NearbyNetwork::new());
    let studio = run_with_desk(
        &wire,
        &network,
        "studio",
        1,
        &[placed_at(1, "studio", 2, 1), placed_at(2, "pc", 3, 1)],
    );
    let folder = kept(&[placed_at(2, "pc", 2, 1), placed_at(1, "studio", 1, 1)]);
    let (mut ports, _pc) = ports_kept_in(network.join(), wire.join(fingerprint(2)), &folder);
    let remote_desktop = FakeRemoteDesktop::set_to(RemoteDesktopStatus::Off);
    ports.remote_desktop = Box::new(remote_desktop.clone());
    let (to_pc, inbox) = mailbox();
    let pc = thread::spawn(move || {
        run(
            State::new(computer_with_fingerprint(2, "pc"), fingerprint(2)),
            ports,
            &inbox,
        );
    });
    let shows = |there| {
        move |snapshot: &Snapshot| {
            matches!(
                snapshot.connections.as_slice(),
                [connection] if connection.remote_desktop == there
            )
        }
    };
    let off = shows(RemoteDesktopThere::Said(RemoteDesktopStatus::Off));
    let presenter = &studio.fakes.presenter;
    let _ = presenter.wait_for("Remote Desktop off there", off);
    let turn_on = || {
        studio.outbox.send(Msg::TurnOnRemoteDesktop(
            computer_with_fingerprint(2, "pc").id,
        ));
    };

    remote_desktop.stay(RemoteDesktopStatus::Off);
    turn_on();
    let told = presenter.wait_for("that it did not turn on", |snapshot| {
        snapshot.toast.is_some()
    });
    assert_eq!(
        told.toast.map(|shown| shown.toast),
        Some(Toast::RemoteDesktopNotOn(computer_with_fingerprint(
            2, "pc"
        )))
    );

    remote_desktop.stay(RemoteDesktopStatus::On);
    turn_on();
    let _ = presenter.wait_for(
        "Remote Desktop on there",
        shows(RemoteDesktopThere::Said(RemoteDesktopStatus::On)),
    );
    assert_eq!(remote_desktop.turned_on(), 2);

    to_pc.send(Msg::Quit);
    pc.join().expect("the core loop ends on Quit");
    studio.quit();
}

/// A Mac whose one connection goes over Wi-Fi while `AirDrop` is discoverable shows the notice, opens `AirDrop`'s
/// settings from it, and takes it away once `AirDrop` is off. The other computer has no `AirDrop` and shows nothing.
#[test]
fn the_airdrop_notice_comes_and_goes_through_the_loop() {
    let wire = Wire::new();
    let air = run_on(&wire, "air", 2);
    let (discovery, network) = fake_discovery();
    let (mut ports, fakes) = ports(discovery, wire.join(fingerprint(1)).over_wifi());
    let airdrop = FakeAirDrop::set_to(Visibility::Discoverable);
    ports.airdrop = Box::new(airdrop.clone());
    let (outbox, inbox) = mailbox();
    let studio = thread::spawn(move || {
        run(
            State::new(computer_with_fingerprint(1, "studio"), fingerprint(1)),
            ports,
            &inbox,
        );
    });
    // Only the studio hears of the air, so only it dials: one connection, from the start.
    network.wait_until_started();
    network.hear(&Nearby {
        computer: computer_with_fingerprint(2, "air"),
        addresses: vec![SocketAddr::from((
            Ipv4Addr::LOCALHOST,
            air.listening_on().get(),
        ))],
    });

    let _ = fakes.presenter.wait_for("the AirDrop notice", |snapshot| {
        snapshot.airdrop_notice && one_connection_to(2)(snapshot)
    });
    outbox.send(Msg::OpenAirDropSettings);
    airdrop.wait_for_settings_opened(1);

    airdrop.set(Visibility::Hidden);
    let seen = fakes.presenter.count();
    fakes.clock.set(at(2));
    outbox.send(Msg::Woke);
    let _ = fakes
        .presenter
        .wait_for_after(seen, "no AirDrop notice", |snapshot| {
            !snapshot.airdrop_notice
        });

    outbox.send(Msg::Quit);
    studio.join().expect("the core loop ends on Quit");
    assert_eq!(airdrop.settings_opened(), 1);
    assert!(!air.fakes.presenter.ever(|snapshot| snapshot.airdrop_notice));
    air.quit();
}

#[test]
fn the_loop_starts_and_stops_the_mouse_and_keyboard() {
    let (discovery, _network) = fake_discovery();
    let (ports, fakes) = ports(discovery, Wire::new().join(fingerprint(5)));
    let (outbox, inbox) = mailbox();
    let core = thread::spawn(move || {
        run(
            State::new(computer("studio", "studio-mac"), fingerprint(5)),
            ports,
            &inbox,
        );
    });

    fakes.input_capture.wait_for_starts(1);
    fakes.input_emulation.wait_for_starts(1);

    outbox.send(Msg::StopSharing);
    fakes.input_capture.wait_for_stops(1);
    fakes.input_emulation.wait_for_stops(1);

    outbox.send(Msg::StartSharing);
    fakes.input_capture.wait_for_starts(2);
    fakes.input_emulation.wait_for_starts(2);

    outbox.send(Msg::Quit);
    core.join().expect("the core loop ends on Quit");
    assert_eq!(fakes.input_capture.stops(), 2);
    assert_eq!(fakes.input_emulation.stops(), 2);
}

#[test]
fn a_refused_permission_does_not_stop_the_loop() {
    let (discovery, _network) = fake_discovery();
    let (mut ports, fakes) = ports(discovery, Wire::new().join(fingerprint(5)));
    let capture = FakeInputCapture::new().refusing(input_capture::Error::PermissionNeeded(
        "Accessibility".to_owned(),
    ));
    capture.set_permissions(burrow_domain::InputStatus::MissingBoth);
    let emulation =
        FakeInputEmulation::new().refusing(input_emulation::Error::Failed("no way in".to_owned()));
    ports.input_capture = Box::new(capture.clone());
    ports.input_emulation = Box::new(emulation.clone());
    let (outbox, inbox) = mailbox();
    let core = thread::spawn(move || {
        run(
            State::new(computer("studio", "studio-mac"), fingerprint(5)),
            ports,
            &inbox,
        );
    });

    // A capture error can mention just one permission. The separate OS read finds both.
    let _ = fakes
        .presenter
        .wait_for("listening without input access", |snapshot| {
            matches!(snapshot.listening, ListeningStatus::On(_))
                && snapshot.input == burrow_domain::InputStatus::MissingBoth
        });
    outbox.send(Msg::Quit);
    core.join().expect("the core loop ends on Quit");

    assert_eq!((capture.starts(), emulation.starts()), (0, 0));
}

fn placed_at(number: u8, name: &str, column: u8, row: u8) -> Placed {
    Placed {
        computer: computer_with_fingerprint(number, name),
        cell: Cell::new(column, row).expect("a test cell is on the board"),
        arranger: Arranger::ThisComputer,
    }
}

fn click() -> Input {
    Input::Button {
        button: Button::Left,
        press: Press::Down,
    }
}

fn key() -> Input {
    Input::Key {
        key: KeyCode::from_usage(0x04).expect("0x04 is a key"),
        press: Press::Down,
    }
}

/// Studio (fingerprint 5) and air (8) on one wire and network, each with the other beside it on its desk, connected, and
/// each watching the edge toward the other.
fn studio_and_air_side_by_side() -> (Running, Running) {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_with_desk(
        &wire,
        &network,
        "studio",
        5,
        &[placed_at(5, "studio", 2, 1), placed_at(8, "air", 3, 1)],
    );
    let air = run_with_desk(
        &wire,
        &network,
        "air",
        8,
        &[placed_at(8, "air", 2, 1), placed_at(5, "studio", 1, 1)],
    );
    let _ = studio
        .fakes
        .presenter
        .wait_for("one connection, to air", one_connection_to(8));
    let _ = air
        .fakes
        .presenter
        .wait_for("one connection, to studio", one_connection_to(5));
    studio.fakes.input_capture.wait_for_watched(&[Edge::Right]);
    air.fakes.input_capture.wait_for_watched(&[Edge::Left]);
    (studio, air)
}

#[test]
fn the_pointer_crosses_to_the_computer_beside_and_comes_back() {
    let (studio, air) = studio_and_air_side_by_side();

    studio
        .fakes
        .input_capture
        .cross_at(Edge::Right, Along::START);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);
    assert_eq!(
        air.fakes.input_emulation.entered(),
        [(Edge::Left, Along::START)],
        "crossed at the top of studio's right edge, it comes in at the top of air's left edge"
    );

    // Past the moment after coming in when crossing back is taken for the pointer resting on the edge.
    air.fakes.clock.set(at(1));
    air.fakes.input_capture.reach_at(Edge::Left, Along::END);
    studio.fakes.input_capture.wait_for_releases(1);
    air.fakes.input_emulation.wait_for_releases(1);
    assert_eq!(
        studio.fakes.input_capture.released_to(),
        [(Edge::Right, Along::END)],
        "back at the bottom of air's left edge, it comes in at the bottom of studio's right edge"
    );

    // The same on studio, which the pointer came back to.
    studio.fakes.clock.set(at(1));
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(key());
    air.fakes
        .input_emulation
        .wait_for_emulated(&[click(), key()]);

    studio.quit();
    air.quit();
}

#[test]
fn the_other_computer_receives_each_gesture_step_and_releases_a_rotation_in_progress() {
    let (studio, air) = studio_and_air_side_by_side();
    let capture = &studio.fakes.input_capture;
    let emulation = &air.fakes.input_emulation;
    let rotate = |phase, degrees| Input::Gesture(Gesture::Rotate { phase, degrees });
    let steps = [
        Input::Gesture(Gesture::SmartZoom),
        rotate(GesturePhase::Began, 0.0),
        rotate(GesturePhase::Changed, 4.5),
        rotate(GesturePhase::Changed, -1.25),
    ];
    capture.cross(Edge::Right);
    for step in steps {
        capture.input(step);
    }
    emulation.wait_for_emulated(&steps);
    capture.release_keys_pressed();
    emulation.wait_for_releases(1);
    assert_eq!(emulation.emulated(), steps);
    studio.quit();
    air.quit();
}

#[test]
fn a_locked_computer_takes_keyboard_and_mouse_and_reports_the_way_back() {
    use input_capture::Screen;
    let (studio, air) = studio_and_air_side_by_side();
    let sender = &studio.fakes.input_capture;
    let receiver = &air.fakes.input_capture;
    receiver.set_screen(Screen::Locked);
    receiver.wait_for_watched(&[]);
    sender.cross(Edge::Right);
    sender.input(key());
    sender.input(click());
    air.fakes
        .input_emulation
        .wait_for_emulated(&[key(), click()]);
    receiver.wait_for_watched(&[Edge::Left]);
    receiver.reach(Edge::Left);
    sender.wait_for_releases(1);
    air.fakes.input_emulation.wait_for_releases(1);
    receiver.wait_for_watched(&[]);
    receiver.set_screen(Screen::Ready);
    receiver.wait_for_watched(&[Edge::Left]);
    assert_eq!(receiver.starts(), 1);
    assert_eq!(receiver.stops(), 0);
    studio.quit();
    air.quit();
}

#[test]
fn a_refused_crossing_returns_the_pointer_before_an_input_is_put_in() {
    let (studio, air) = studio_and_air_side_by_side();
    air.fakes.input_emulation.refuse_next_entry();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    studio.fakes.input_capture.wait_for_releases(1);
    air.fakes.input_emulation.wait_for_releases(1);
    assert_eq!(air.fakes.input_emulation.entered(), []);
    assert_eq!(air.fakes.input_emulation.emulated(), []);
    studio.quit();
    air.quit();
}

#[test]
fn loss_and_regrant_change_both_desks_without_reconnecting() {
    use burrow_domain::InputStatus;

    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);

    air.fakes
        .input_capture
        .set_permissions(InputStatus::MissingInputMonitoring);
    studio.fakes.input_capture.wait_for_releases(1);
    studio.fakes.input_capture.wait_for_watched(&[]);
    air.fakes.input_capture.wait_for_stops(1);
    air.fakes.input_emulation.wait_for_releases(1);
    studio
        .fakes
        .presenter
        .wait_for("air lost Input Monitoring", |snapshot| {
            snapshot
                .connections
                .iter()
                .any(|peer| peer.input == InputStatus::MissingInputMonitoring)
        });
    air.fakes
        .input_capture
        .set_permissions(InputStatus::Allowed);
    air.fakes.clock.set(at(3));
    air.outbox.send(Msg::Woke);
    studio.fakes.input_capture.wait_for_watched(&[Edge::Right]);
    air.fakes.input_capture.wait_for_watched(&[Edge::Left]);
    studio.quit();
    air.quit();
}

#[test]
fn the_release_keys_bring_the_pointer_back_and_let_go_of_the_keys_there() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);

    studio.fakes.input_capture.release_keys_pressed();

    air.fakes.input_emulation.wait_for_releases(1);
    studio.quit();
    air.quit();
}

#[test]
fn after_quiet_only_new_presses_and_their_repeats_and_releases_reach_emulation() {
    let (studio, air) = studio_and_air_side_by_side();
    let capture = &studio.fakes.input_capture;
    let emulation = &air.fakes.input_emulation;
    let code = KeyCode::from_usage(0x04).expect("0x04 is a key");
    let repeat = Input::KeyRepeat { key: code };
    let up = Input::Key {
        key: code,
        press: Press::Up,
    };
    let release = Input::Button {
        button: Button::Left,
        press: Press::Up,
    };
    capture.cross(Edge::Right);
    capture.input(key());
    capture.input(click());
    emulation.wait_for_emulated(&[key(), click()]);

    // Studio's clock stands still, so it says nothing more; on air the quiet runs out.
    air.fakes.clock.set(at(1));
    emulation.wait_for_releases(1);

    for input in [repeat, up, release, key(), repeat, up, click(), release] {
        capture.input(input);
    }
    // Leave follows every input on the same stream.
    capture.release_keys_pressed();
    emulation.wait_for_releases(2);
    assert_eq!(
        emulation.emulated(),
        [key(), click(), key(), repeat, up, click(), release]
    );
    studio.quit();
    air.quit();
}

#[test]
fn this_computers_own_mouse_takes_control_back_from_the_computer_in_control() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);
    air.fakes.input_capture.wait_for_watching_own_input(true);

    air.fakes.input_capture.use_own_input();

    air.fakes.input_emulation.wait_for_releases(1);
    studio.fakes.input_capture.wait_for_releases(1);
    studio.quit();
    air.quit();
}

#[test]
fn the_button_on_the_computer_the_pointer_went_to_brings_it_back_to_the_other() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);
    air.fakes
        .presenter
        .wait_for("air hears it is in control", |snapshot| {
            matches!(snapshot.in_control, InControl::Receiving { .. })
        });

    air.outbox.send(Msg::BringPointerBack);

    air.fakes.input_emulation.wait_for_releases(1);
    studio.fakes.input_capture.wait_for_releases(1);
    for computer in [&studio, &air] {
        computer
            .fakes
            .presenter
            .wait_for("control back here", |snapshot| {
                snapshot.in_control == InControl::Here
            });
    }
    studio.quit();
    air.quit();
}

#[test]
fn the_button_on_the_computer_the_pointer_came_from_brings_it_back() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);

    studio.outbox.send(Msg::BringPointerBack);

    studio.fakes.input_capture.wait_for_releases(1);
    air.fakes.input_emulation.wait_for_releases(1);
    studio.quit();
    air.quit();
}

#[test]
fn the_core_keeps_the_capture_while_it_runs() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);
    assert_eq!(studio.fakes.input_capture.keeps(), 0, "no probe due yet");

    // Past the first probe, before the answer is due.
    studio
        .fakes
        .clock
        .set(Timestamp::from_start(Duration::from_millis(200)));

    studio.fakes.input_capture.wait_for_keeps(1);
    studio.quit();
    air.quit();
}

#[test]
fn a_computer_that_quits_while_in_control_has_its_keys_let_go() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.input_capture.cross(Edge::Right);
    studio.fakes.input_capture.input(click());
    air.fakes.input_emulation.wait_for_emulated(&[click()]);

    studio.quit();

    air.fakes.input_emulation.wait_for_releases(1);
    air.quit();
}

#[test]
fn a_copy_on_one_computer_is_written_on_the_other() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.clipboard.copy("from studio");
    air.fakes.clipboard.wait_for_write();
    let written = air.fakes.clipboard.written();
    let Copied::Whole(expected) = Copied::from_text("from studio") else {
        panic!("short text is whole");
    };
    assert_eq!(written, [expected]);
    studio.quit();
    air.quit();
}

#[test]
fn what_one_computer_writes_is_not_sent_back() {
    let (studio, air) = studio_and_air_side_by_side();
    studio.fakes.clipboard.copy("from studio");
    air.fakes.clipboard.wait_for_write();
    // Drain air first: an echo of its write would reach studio before studio processes Quit.
    air.quit();
    let clipboard = studio.fakes.clipboard.clone();
    studio.quit();
    assert_eq!(clipboard.written(), []);
}

/// What `number`'s card shows on a desk: its cell, how it stands and who arranges it.
fn card_of(snapshot: &Snapshot, number: u8) -> Option<(Cell, ComputerStatus, Arranger)> {
    snapshot
        .desk
        .iter()
        .find(|on_desk| on_desk.computer.id == ComputerId::from_fingerprint(fingerprint(number)))
        .map(|on_desk| (on_desk.cell, on_desk.status, on_desk.arranger))
}

fn at_cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn connected_at(number: u8, cell: Cell, arranger: Arranger) -> impl Fn(&Snapshot) -> bool {
    move |snapshot| card_of(snapshot, number) == Some((cell, ComputerStatus::Connected, arranger))
}

#[test]
fn placing_a_computer_asks_its_user_for_the_code_and_the_right_one_pairs_the_two() {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_on_network(&wire, &network, "studio", 5);
    let air = run_on_network(&wire, &network, "air", 8);
    let _ = studio
        .fakes
        .presenter
        .wait_for("one connection, to air", one_connection_to(8));

    studio.outbox.send(Msg::Place {
        computer: computer_with_fingerprint(8, "air").id,
        cell: at_cell(3, 1),
    });
    let waiting = studio
        .fakes
        .presenter
        .wait_for("the code on air's card", |snapshot| {
            matches!(
                card_of(snapshot, 8),
                Some((_, ComputerStatus::Waiting(_), _))
            )
        });
    let Some((_, ComputerStatus::Waiting(code), _)) = card_of(&waiting, 8) else {
        unreachable!("the snapshot was waited for with this card");
    };
    let asked = air
        .fakes
        .presenter
        .wait_for("studio asking", |snapshot| snapshot.pairing.is_some());
    assert_eq!(
        asked.pairing.map(|ask| ask.computer.name),
        Some(computer_with_fingerprint(5, "studio").name)
    );
    air.outbox.send(Msg::EnterPairingCode {
        computer: computer_with_fingerprint(5, "studio").id,
        code,
        replacing: None,
    });

    let _ = studio.fakes.presenter.wait_for(
        "air paired where studio's user put it",
        connected_at(8, at_cell(3, 1), Arranger::ThisComputer),
    );
    let paired = air.fakes.presenter.wait_for(
        "studio paired in the mirrored cell, arranged by studio",
        connected_at(5, at_cell(1, 1), Arranger::Other),
    );
    assert_eq!(paired.pairing, None);

    studio.quit();
    air.quit();
}

/// What `number`'s card says of where the two desks disagree, on a desk with it.
fn disagreement_of(snapshot: &Snapshot, number: u8) -> Option<Disagreement> {
    snapshot
        .desk
        .iter()
        .find(|on_desk| on_desk.computer.id == ComputerId::from_fingerprint(fingerprint(number)))
        .and_then(|on_desk| on_desk.disagreement.clone())
}

/// The case of #66: macpro-xiyo has a new key, 5. Butterbook, 8, keeps it under the key it had before, 9, in the cell
/// macpro-xiyo is about to ask for, and air, 7, at the top left. Macpro-xiyo places butterbook at its right, which asks
/// its user for the code.
fn macpro_asks_butterbook_with_its_old_key_on_the_desk() -> (Running, Running, Snapshot) {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let butterbook = run_with_desk(
        &wire,
        &network,
        "butterbook",
        8,
        &[
            placed_at(8, "butterbook", 2, 1),
            Placed {
                arranger: Arranger::Other,
                ..placed_at(9, "macpro-xiyo", 1, 1)
            },
            placed_at(7, "air", 0, 0),
        ],
    );
    let macpro = run_on_network(&wire, &network, "macpro-xiyo", 5);
    let _ = macpro
        .fakes
        .presenter
        .wait_for("one connection, to butterbook", one_connection_to(8));
    macpro.outbox.send(Msg::Place {
        computer: computer_with_fingerprint(8, "butterbook").id,
        cell: at_cell(3, 1),
    });
    let asked = butterbook
        .fakes
        .presenter
        .wait_for("macpro-xiyo asking", |snapshot| snapshot.pairing.is_some());
    (macpro, butterbook, asked)
}

fn code_shown_for(running: &Running, number: u8) -> burrow_domain::PairingCode {
    let waiting = running
        .fakes
        .presenter
        .wait_for("the code on the card", |snapshot| {
            matches!(
                card_of(snapshot, number),
                Some((_, ComputerStatus::Waiting(_), _))
            )
        });
    let Some((_, ComputerStatus::Waiting(code), _)) = card_of(&waiting, number) else {
        unreachable!("the snapshot was waited for with this card");
    };
    code
}

#[test]
fn a_new_key_said_to_replace_the_old_one_takes_its_cell_and_both_desks_agree() {
    let (macpro, butterbook, asked) = macpro_asks_butterbook_with_its_old_key_on_the_desk();
    let old = computer_with_fingerprint(9, "macpro-xiyo");
    assert_eq!(
        asked.pairing.as_ref().and_then(|ask| ask.namesake.clone()),
        Some(old.clone())
    );

    butterbook.outbox.send(Msg::EnterPairingCode {
        computer: computer_with_fingerprint(5, "macpro-xiyo").id,
        code: code_shown_for(&macpro, 8),
        replacing: Some(old.id),
    });

    let on_macpro = macpro.fakes.presenter.wait_for(
        "butterbook paired at macpro-xiyo's right",
        connected_at(8, at_cell(3, 1), Arranger::ThisComputer),
    );
    let on_butterbook = butterbook.fakes.presenter.wait_for(
        "macpro-xiyo paired at butterbook's left, where its old key stood",
        connected_at(5, at_cell(1, 1), Arranger::Other),
    );
    assert_eq!(
        card_of(&on_butterbook, 9),
        None,
        "the old key is off the desk"
    );
    assert_eq!(disagreement_of(&on_butterbook, 5), None);
    assert!(
        !macpro
            .fakes
            .presenter
            .ever(|snapshot| disagreement_of(snapshot, 8).is_some()),
        "macpro-xiyo never heard that the desks disagree"
    );
    assert_eq!(disagreement_of(&on_macpro, 8), None);
    // Each watches the edge the other stands at, so the pointer crosses both ways.
    macpro.fakes.input_capture.wait_for_watched(&[Edge::Right]);
    butterbook
        .fakes
        .input_capture
        .wait_for_watched(&[Edge::Left]);

    macpro.quit();
    butterbook.quit();
}

#[test]
fn a_mirrored_cell_taken_shows_on_both_desks_until_the_one_in_the_way_is_taken_off() {
    let (macpro, butterbook, _) = macpro_asks_butterbook_with_its_old_key_on_the_desk();

    butterbook.outbox.send(Msg::EnterPairingCode {
        computer: computer_with_fingerprint(5, "macpro-xiyo").id,
        code: code_shown_for(&macpro, 8),
        replacing: None,
    });

    let on_butterbook = butterbook.fakes.presenter.wait_for(
        "macpro-xiyo paired, kept out of the cell its old key holds",
        |snapshot| disagreement_of(snapshot, 5).is_some(),
    );
    assert_eq!(
        disagreement_of(&on_butterbook, 5),
        Some(Disagreement::Here {
            by: computer_with_fingerprint(9, "macpro-xiyo")
        })
    );
    assert_eq!(
        card_of(&on_butterbook, 5),
        Some((at_cell(1, 0), ComputerStatus::Connected, Arranger::Other)),
        "the free cell nearest, not silently: both desks say so"
    );
    let _ =
        macpro
            .fakes
            .presenter
            .wait_for("butterbook paired, its desk disagreeing", |snapshot| {
                card_of(snapshot, 8)
                    .is_some_and(|(_, status, _)| status == ComputerStatus::Connected)
                    && disagreement_of(snapshot, 8)
                        == Some(Disagreement::There {
                            by: computer_with_fingerprint(9, "macpro-xiyo").name,
                        })
            });

    // Butterbook's user takes the old key off the desk.
    butterbook.outbox.send(Msg::UndoPlace(
        computer_with_fingerprint(9, "macpro-xiyo").id,
    ));

    let _ = butterbook.fakes.presenter.wait_for(
        "macpro-xiyo moved into the cell it asks for",
        |snapshot| {
            card_of(snapshot, 5)
                == Some((at_cell(1, 1), ComputerStatus::Connected, Arranger::Other))
                && disagreement_of(snapshot, 5).is_none()
        },
    );
    let _ = macpro
        .fakes
        .presenter
        .wait_for("the desks agree on macpro-xiyo too", |snapshot| {
            card_of(snapshot, 8)
                == Some((
                    at_cell(3, 1),
                    ComputerStatus::Connected,
                    Arranger::ThisComputer,
                ))
                && disagreement_of(snapshot, 8).is_none()
        });

    macpro.quit();
    butterbook.quit();
}

#[test]
fn two_desks_kept_against_each_other_end_up_mirrored() {
    // Each kept the other on its right, as two desks arranged apart by an earlier build may.
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_with_desk(
        &wire,
        &network,
        "studio",
        5,
        &[placed_at(5, "studio", 2, 1), placed_at(8, "air", 3, 1)],
    );
    let air = run_with_desk(
        &wire,
        &network,
        "air",
        8,
        &[placed_at(8, "air", 2, 1), placed_at(5, "studio", 3, 1)],
    );

    // The smaller fingerprint arranges the two, and the other mirrors it.
    let _ = studio.fakes.presenter.wait_for(
        "air paired where studio has it",
        connected_at(8, at_cell(3, 1), Arranger::ThisComputer),
    );
    let _ = air.fakes.presenter.wait_for(
        "studio paired on air's left, arranged by studio",
        connected_at(5, at_cell(1, 1), Arranger::Other),
    );

    studio.quit();
    air.quit();
}

#[test]
fn a_move_where_the_two_are_arranged_is_mirrored_and_one_on_the_other_side_is_refused() {
    let (studio, air) = studio_and_air_side_by_side();
    let _ = air.fakes.presenter.wait_for(
        "studio paired on air's left",
        connected_at(5, at_cell(1, 1), Arranger::Other),
    );

    air.outbox.send(Msg::Move {
        computer: computer_with_fingerprint(5, "studio").id,
        cell: at_cell(0, 0),
    });
    studio.outbox.send(Msg::Move {
        computer: computer_with_fingerprint(8, "air").id,
        cell: at_cell(2, 0),
    });

    let _ = air.fakes.presenter.wait_for(
        "studio below air, mirroring studio's desk",
        connected_at(5, at_cell(2, 2), Arranger::Other),
    );
    assert!(
        !air.fakes
            .presenter
            .ever(|snapshot| card_of(snapshot, 5).is_some_and(|(cell, ..)| cell == at_cell(0, 0))),
        "air's own move of studio was refused"
    );
    air.fakes.input_capture.wait_for_watched(&[Edge::Bottom]);

    studio.quit();
    air.quit();
}

/// Air on the network first, then studio, whose SSH config names air as `air` and reaches air's Burrow there.
fn studio_reaching_air_over_ssh() -> (Running, Running) {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let air = run_on_network(&wire, &network, "air", 8);
    let ssh = SshNetwork::new();
    ssh.add("air", &air.fakes.commands);
    let studio = run_reaching(&wire, &network, "studio", 5, &MemoryFolder::at_home(), &ssh);
    let _ = studio
        .fakes
        .presenter
        .wait_for("one connection, to air", one_connection_to(8));
    (studio, air)
}

#[test]
fn pair_over_ssh_on_a_waiting_card_pairs_both_desks_without_the_code() {
    let (studio, air) = studio_reaching_air_over_ssh();
    studio.outbox.send(Msg::Place {
        computer: computer_with_fingerprint(8, "air").id,
        cell: at_cell(3, 1),
    });
    let waiting = studio
        .fakes
        .presenter
        .wait_for("air waiting, with its SSH host", |snapshot| {
            matches!(
                card_of(snapshot, 8),
                Some((_, ComputerStatus::Waiting(_), _))
            )
        });
    let air_host = waiting
        .desk
        .iter()
        .find(|on_desk| on_desk.computer.id == computer_with_fingerprint(8, "air").id)
        .and_then(|on_desk| on_desk.ssh_host.clone());
    assert_eq!(
        air_host.map(|host| host.to_string()),
        Some("air".to_owned())
    );

    studio.outbox.send(Msg::PairOverSsh {
        computer: computer_with_fingerprint(8, "air").id,
        replace: false,
    });

    let _ = studio.fakes.presenter.wait_for(
        "air paired where studio's user put it",
        connected_at(8, at_cell(3, 1), Arranger::ThisComputer),
    );
    let paired = air.fakes.presenter.wait_for(
        "studio paired in the mirrored cell, arranged by studio",
        connected_at(5, at_cell(1, 1), Arranger::Other),
    );
    assert_eq!(paired.pairing, None, "air's code dialog is answered");
    let _ = studio
        .fakes
        .presenter
        .wait_for("the toast that says so", |snapshot| {
            matches!(
                snapshot.toast.as_ref().map(|shown| &shown.toast),
                Some(Toast::PairedOverSsh { .. })
            )
        });

    studio.quit();
    air.quit();
}

#[test]
fn burrow_pair_ssh_in_a_terminal_places_the_other_computer_beside_and_both_desks_agree() {
    let (studio, air) = studio_reaching_air_over_ssh();

    let answer = studio.fakes.commands.run(Command::PairOverSsh {
        host: Host::from_claim("air").expect("a test host is valid"),
        replace: false,
    });

    assert_eq!(
        answer,
        Answer::PairedOverSsh {
            computer: computer_with_fingerprint(8, "air"),
            host: Host::from_claim("air").expect("a test host is valid"),
        }
    );
    let _ = studio.fakes.presenter.wait_for(
        "air beside studio, arranged by studio",
        connected_at(8, at_cell(3, 1), Arranger::ThisComputer),
    );
    let _ = air.fakes.presenter.wait_for(
        "studio in the mirrored cell",
        connected_at(5, at_cell(1, 1), Arranger::Other),
    );

    studio.quit();
    air.quit();
}

#[test]
fn a_burrow_opened_again_brings_the_window_of_the_one_that_runs_forward() {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_on_network(&wire, &network, "studio", 5);

    let answer = studio.fakes.commands.run(Command::Show);

    assert_eq!(answer, Answer::Shown);
    assert_eq!(studio.fakes.presenter.brought_forward(), 1);
    studio.quit();
}

#[test]
fn keys_pasted_on_both_computers_pair_them_and_the_smaller_fingerprint_arranges() {
    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let studio = run_on_network(&wire, &network, "studio", 5);
    let air = run_on_network(&wire, &network, "air", 8);
    let studio_key = answer_key(&studio);
    let air_key = answer_key(&air);

    for (running, other_key) in [(&studio, air_key), (&air, studio_key)] {
        running.outbox.send(Msg::KeyPasted(Some(other_key)));
        let _ = running
            .fakes
            .presenter
            .wait_for("asked whether to trust it", |snapshot| {
                snapshot.trusting.is_some()
            });
        running.outbox.send(Msg::TrustPastedKey);
    }

    let _ = studio.fakes.presenter.wait_for(
        "air beside studio, arranged by studio",
        connected_at(8, at_cell(3, 1), Arranger::ThisComputer),
    );
    let _ = air.fakes.presenter.wait_for(
        "studio in the mirrored cell, arranged by studio",
        connected_at(5, at_cell(1, 1), Arranger::Other),
    );

    studio.quit();
    air.quit();
}

fn answer_key(running: &Running) -> burrow_domain::ComputerKey {
    match running.fakes.commands.run(Command::Key) {
        Answer::Key(key) => key,
        other => panic!("no key: {other:?}"),
    }
}

#[test]
fn automatic_updates_restart_during_control_and_reconnect_with_the_same_desk() {
    use burrow_app::port::updates::{Channel, Release};
    use burrow_testkit::FakeUpdates;

    let wire = Wire::new();
    let network = NearbyNetwork::new();
    let folder = kept(&[placed_at(5, "studio", 2, 1), placed_at(8, "air", 3, 1)]);
    folder.open().keep_automatic_updates(false).expect("off");
    let (mut ports, fakes) = ports_kept_in(network.join(), wire.join(fingerprint(5)), &folder);
    let preview = |n| Release {
        version: [2, 0, 0],
        channel: Channel::Preview(n),
    };
    ports.updates = Box::new(FakeUpdates::offering(preview(1), vec![preview(2)]));
    let (outbox, inbox) = mailbox();
    let core = thread::spawn(move || {
        let state = State::new(computer_with_fingerprint(5, "studio"), fingerprint(5));
        run(state, ports, &inbox)
    });
    let air = run_with_desk(
        &wire,
        &network,
        "air",
        8,
        &[placed_at(8, "air", 2, 1), placed_at(5, "studio", 1, 1)],
    );
    fakes.input_capture.wait_for_watched(&[Edge::Right]);
    fakes.input_capture.cross(Edge::Right);
    fakes.input_capture.input(key());
    air.fakes.input_emulation.wait_for_emulated(&[key()]);

    outbox.send(Msg::SetAutomaticUpdates(true));
    fakes.input_capture.wait_for_releases(1);
    air.fakes.input_emulation.wait_for_releases(1);
    assert_eq!(
        core.join().expect("update ends the core"),
        Ending::Updated(Sharing::On)
    );
    assert_eq!(folder.open().automatic_updates(), Ok(Some(true)));

    let studio = run_kept_in(&wire, &network, "studio", 5, &folder);
    studio.fakes.input_capture.wait_for_watched(&[Edge::Right]);
    air.fakes.input_capture.wait_for_watched(&[Edge::Left]);
    studio.quit();
    air.quit();
}
