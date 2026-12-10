//! The core loop with every port faked: it runs on its own thread as in the app, and the test plays the network.

use std::thread;

use burrow_app::port::discovery;
use burrow_app::{DiscoveryStatus, Msg, Ports, State, mailbox, run};
use burrow_domain::{Notice, NoticeKind};
use burrow_testkit::build::{at, computer, id, nearby, waiting};
use burrow_testkit::{
    FakeDiscovery, ManualClock, RecordingNotifier, RecordingPresenter, fake_discovery,
};

struct Fakes {
    presenter: RecordingPresenter,
    notifier: RecordingNotifier,
    clock: ManualClock,
}

fn ports(discovery: FakeDiscovery) -> (Ports, Fakes) {
    let fakes = Fakes {
        presenter: RecordingPresenter::default(),
        notifier: RecordingNotifier::default(),
        clock: ManualClock::default(),
    };
    let ports = Ports {
        discovery: Box::new(discovery),
        presenter: Box::new(fakes.presenter.clone()),
        notifier: Box::new(fakes.notifier.clone()),
        clock: Box::new(fakes.clock.clone()),
    };
    (ports, fakes)
}

#[test]
fn the_loop_puts_what_it_hears_on_the_shelf_and_leaves_the_network_on_quit() {
    let (discovery, network) = fake_discovery();
    let (ports, fakes) = ports(discovery);
    let (outbox, inbox) = mailbox();
    let core =
        thread::spawn(move || run(State::new(computer("studio", "studio-mac")), ports, &inbox));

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
    let (ports, fakes) = ports(discovery.refusing(error.clone()));
    let (outbox, inbox) = mailbox();
    outbox.send(Msg::Quit);
    run(State::new(computer("studio", "studio-mac")), ports, &inbox);

    let snapshot = fakes
        .presenter
        .last()
        .expect("the screen was given a snapshot");
    assert_eq!(snapshot.discovery, DiscoveryStatus::Failed(error));
}
