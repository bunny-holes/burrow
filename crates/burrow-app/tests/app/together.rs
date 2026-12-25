//! Two or three computers, each with a core of its own, while their people, their systems and the network do what they
//! like in any order. All the while no key stays down where nobody drives, no core runs without a pause, and no news is
//! told that is not so. In the end the computers found each other again, each two agree on what they are to one another,
//! and all of it works.
//!
//! `update` over the in-memory transport. The other ports are played here, as their docs say they behave.

mod computers;

use burrow_app::port::airdrop::Visibility;
use burrow_app::{
    ComputerStatus, Connection, InControl, InputStatus, Msg, OnDesk, Reach, RemoteDesktopThere,
    Sharing, Snapshot,
};
use burrow_domain::{Cell, ComputerId, Copied, Edge, Input, Press, Whereabouts, is_of_tailscale};
use burrow_testkit::build::fingerprint;
use proptest::prelude::*;

use computers::{One, Together, at, input};

/// The computers from left to right. Of two fingerprints the smaller decides, so it is not always the left one's.
const NAMES: [&str; 3] = ["left", "middle", "right"];
const NUMBERS: [u8; 3] = [5, 8, 3];

/// What may happen. A computer is told by its index, counted on from the first where a case has only two.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// Time goes by, and nobody handles anything.
    Pass(u64),
    /// Time goes by, and all keep up.
    Calm(u64),
    /// The oldest of what is on its way to it arrives in its mailbox.
    Arrive(usize),
    /// It handles the oldest message in its mailbox, or wakes when it wanted to.
    Handle(usize),

    /// Its person moves the pointer over an edge.
    Cross(usize, Edge),
    /// Its person presses, or lets go of, one of a few keys or a button.
    Press(usize, u8),
    Move(usize),
    /// Its person takes the pointer back with the release keys, or from the menu.
    ReleaseKeys(usize),
    BringBack(usize),
    /// The pointer that another one moves here reaches an edge.
    Reach(usize, Edge),
    /// Its own mouse is used.
    OwnInput(usize),
    /// What is put in has no effect there, or has again.
    Block(usize, bool),

    StopSharing(usize),
    StartSharing(usize),
    NetworkLeft(usize),
    NetworkSettled(usize),
    /// The connection between two breaks.
    Cut(usize, usize),
    /// The closes on their way to it are lost: it learns of them when the connections went quiet.
    LoseCloses(usize),
    /// It is not heard nearby for a moment.
    Unheard(usize),
    Heard,
    /// Burrow ends and is opened again.
    Restart(usize),
    /// Burrow dies without a word and is opened again.
    Crash(usize),

    Place(usize, usize, Cell),
    /// Its person types the code another one shows, or a wrong one.
    TypeCode(usize, bool),
    Decline(usize),
    UndoPlace(usize, usize),
    EndPairing(usize, usize),
    Ignore(usize, usize),
    Restore(usize, usize),
    MoveTo(usize, usize, Cell),
    /// Its person says yes to the key of another one, in the window or in a terminal.
    TrustKey(usize, usize),

    /// It is carried to another network, or all of them are.
    Go(usize, u8),
    AllGo(u8),
    /// The network it is on is a new place, or belongs to the first one it has.
    MakePlace(usize),
    JoinPlace(usize),
    ForgetNetwork(usize),
    ForgetPlace(usize, usize),

    /// The system lets Burrow use the mouse and keyboard no more, or again: noticed when they are started.
    Refuse(usize, bool),
    AirDrop(usize, bool),
    Tailscale(usize, bool),
    RemoteDesktop(usize, bool),
    /// Its person asks another one to turn Remote Desktop on.
    TurnOn(usize, usize),
}

#[derive(Clone, Debug)]
struct Case {
    computers: usize,
    /// All were paired at an earlier start.
    paired: bool,
    /// Whose dials get through to nobody, as behind a firewall.
    in_vain: Option<usize>,
    /// The first address that each tells answers nobody.
    detour: bool,
    /// All have Tailscale on at the start.
    tailscale: bool,
    steps: Vec<Step>,
}

fn case() -> impl Strategy<Value = Case> {
    let steps = proptest::collection::vec(step(), 1..120);
    let in_vain = prop::option::weighted(0.2, which());
    let (paired, detour) = (prop::bool::weighted(0.7), prop::bool::weighted(0.3));
    let tailscale = prop::bool::weighted(0.6);
    (2usize..=3, paired, in_vain, detour, tailscale, steps).prop_map(
        |(computers, paired, in_vain, detour, tailscale, steps)| Case {
            computers,
            paired,
            in_vain,
            detour,
            tailscale,
            steps,
        },
    )
}

fn which() -> impl Strategy<Value = usize> {
    0usize..3
}

fn two() -> impl Strategy<Value = (usize, usize)> {
    (which(), 1usize..3).prop_map(|(one, further)| (one, one + further))
}

fn edge() -> impl Strategy<Value = Edge> {
    prop::sample::select(&Edge::ALL[..])
}

/// Mostly beside the middle: there the pointer crosses.
fn cell() -> impl Strategy<Value = Cell> {
    prop_oneof![
        3 => prop::sample::select(&[(1, 1), (3, 1)][..]),
        1 => (0u8..5, 0u8..3),
    ]
    .prop_map(|(column, row)| Cell::new(column, row).expect("on the board"))
}

fn step() -> impl Strategy<Value = Step> {
    let flag = any::<bool>;
    let time_and_mail = prop_oneof![
        3 => prop_oneof![1u64..40, 40u64..400, 400u64..1500].prop_map(Step::Pass),
        6 => prop_oneof![4 => 1u64..40, 4 => 40u64..400, 4 => 400u64..6000, 1 => Just(130_000)]
            .prop_map(Step::Calm),
        6 => which().prop_map(Step::Arrive),
        8 => which().prop_map(Step::Handle),
    ];
    let pointer = prop_oneof![
        5 => (which(), edge()).prop_map(|(at, edge)| Step::Cross(at, edge)),
        4 => (which(), 0u8..3).prop_map(|(at, key)| Step::Press(at, key)),
        2 => which().prop_map(Step::Move),
        1 => which().prop_map(Step::ReleaseKeys),
        1 => which().prop_map(Step::BringBack),
        3 => (which(), edge()).prop_map(|(at, edge)| Step::Reach(at, edge)),
        1 => which().prop_map(Step::OwnInput),
        1 => (which(), flag()).prop_map(|(at, blocked)| Step::Block(at, blocked)),
    ];
    let network = prop_oneof![
        1 => which().prop_map(Step::StopSharing),
        2 => which().prop_map(Step::StartSharing),
        1 => which().prop_map(Step::NetworkLeft),
        2 => which().prop_map(Step::NetworkSettled),
        2 => two().prop_map(|(one, other)| Step::Cut(one, other)),
        2 => which().prop_map(Step::LoseCloses),
        1 => which().prop_map(Step::Unheard),
        1 => Just(Step::Heard),
        1 => which().prop_map(Step::Restart),
        1 => which().prop_map(Step::Crash),
    ];
    let pairing = prop_oneof![
        6 => (two(), cell()).prop_map(|((at, other), cell)| Step::Place(at, other, cell)),
        8 => (which(), prop::bool::weighted(0.8)).prop_map(|(at, right)| Step::TypeCode(at, right)),
        1 => which().prop_map(Step::Decline),
        1 => two().prop_map(|(at, other)| Step::UndoPlace(at, other)),
        1 => two().prop_map(|(at, other)| Step::EndPairing(at, other)),
        1 => two().prop_map(|(at, other)| Step::Ignore(at, other)),
        1 => two().prop_map(|(at, other)| Step::Restore(at, other)),
        3 => (two(), cell()).prop_map(|((at, other), cell)| Step::MoveTo(at, other, cell)),
        1 => two().prop_map(|(at, other)| Step::TrustKey(at, other)),
    ];
    let places = prop_oneof![
        3 => (which(), 1u8..=2).prop_map(|(at, on)| Step::Go(at, on)),
        3 => (1u8..=2).prop_map(Step::AllGo),
        4 => which().prop_map(Step::MakePlace),
        2 => which().prop_map(Step::JoinPlace),
        1 => which().prop_map(Step::ForgetNetwork),
        1 => (which(), 0usize..2).prop_map(|(at, place)| Step::ForgetPlace(at, place)),
    ];
    let system = prop_oneof![
        2 => (which(), flag()).prop_map(|(at, refused)| Step::Refuse(at, refused)),
        1 => (which(), flag()).prop_map(|(at, on)| Step::AirDrop(at, on)),
        3 => (which(), flag()).prop_map(|(at, on)| Step::Tailscale(at, on)),
        1 => (which(), flag()).prop_map(|(at, on)| Step::RemoteDesktop(at, on)),
        2 => two().prop_map(|(at, other)| Step::TurnOn(at, other)),
    ];
    prop_oneof![
        16 => time_and_mail,
        12 => pointer,
        6 => network,
        8 => pairing,
        4 => places,
        3 => system,
    ]
}

fn card(snapshot: &Snapshot, id: &ComputerId) -> Option<OnDesk> {
    let mut desk = snapshot.desk.iter();
    desk.find(|card| card.computer.id == *id).cloned()
}

fn status(snapshot: &Snapshot, id: &ComputerId) -> Option<ComputerStatus> {
    card(snapshot, id).map(|card| card.status)
}

fn is_over_tailscale(connection: &Connection) -> bool {
    is_of_tailscale(connection.address.ip())
}

/// What holds after every step.
fn holds_always(together: &mut Together) -> Result<(), TestCaseError> {
    let now = together.now;
    for index in 0..together.all.len() {
        // A core that is still due after it woke never waits again.
        if together.all[index].mailbox.is_empty() && together.all[index].wants_to_wake(now) {
            together.apply(index, Msg::Woke);
            let wake = together.all[index].state.wake_at();
            prop_assert!(
                wake.is_none_or(|wake| wake > at(now)),
                "{} spins",
                NAMES[index]
            );
        }
        let one = &together.all[index];
        let is_driven = || {
            let snapshot = one.state.snapshot();
            matches!(snapshot.in_control, InControl::Receiving { .. })
        };
        prop_assert!(
            one.down.is_empty() || is_driven(),
            "nobody drives {}, and {:?} is down there",
            NAMES[index],
            one.down
        );
        prop_assert!(
            one.untrue.is_none(),
            "{} told {:?}",
            NAMES[index],
            one.untrue
        );
    }
    Ok(())
}

/// What holds of each once nothing happened for a while.
fn holds_in_the_end(together: &Together) -> Result<(), TestCaseError> {
    let snapshots: Vec<_> = together
        .all
        .iter()
        .map(|one| one.state.snapshot())
        .collect();
    for ((one, snapshot), name) in together.all.iter().zip(&snapshots).zip(NAMES) {
        prop_assert_eq!(one.said, 0, "{} still talks", name);
        let is_captured = one.captured_until.is_some();
        let named = |name: &String| {
            let mut names = NAMES.into_iter();
            names.position(|known| known == name).expect("one of them")
        };
        match &snapshot.in_control {
            InControl::Here => prop_assert!(!is_captured, "{name} holds the pointer"),
            InControl::Sending { to } => {
                prop_assert!(is_captured, "{name} sends without the pointer");
                let there = &snapshots[named(to)].in_control;
                prop_assert_eq!(there, &InControl::Receiving { from: name.into() });
            }
            InControl::Receiving { from } => {
                let there = named(from);
                let sends = &snapshots[there].in_control;
                prop_assert_eq!(sends, &InControl::Sending { to: name.into() });
                let hand = &together.all[there].hand;
                let is_held =
                    |down: &Input| hand.iter().any(|key| input(*key, Press::Down) == *down);
                prop_assert!(one.down.iter().all(is_held), "a key stays down on {name}");
            }
        }
        let has_one_nearby = !snapshot.connections.iter().all(is_over_tailscale);
        let is_slowed = one.system.airdrop == Visibility::Discoverable && has_one_nearby;
        prop_assert_eq!(snapshot.airdrop_notice, is_slowed, "AirDrop of {}", name);
    }
    for left in 0..snapshots.len() {
        for right in left + 1..snapshots.len() {
            two_agree(together, &snapshots, left, right)?;
            two_are_linked(together, &snapshots, left, right)?;
        }
    }
    Ok(())
}

/// Two paired computers that are not together are linked over Tailscale, on both sides or on none, and one that ended the
/// pairing meanwhile told the other so.
fn two_are_linked(
    together: &Together,
    snapshots: &[Snapshot],
    left: usize,
    right: usize,
) -> Result<(), TestCaseError> {
    let ways = [(left, right), (right, left)];
    let names = [NAMES[left], NAMES[right]];
    let to = |one: usize, other: usize| {
        let other = fingerprint(NUMBERS[other]);
        let connections = snapshots[one].connections.iter();
        connections.filter(move |connection| connection.peer.fingerprint == other)
    };
    let linked = ways.map(|(one, other)| to(one, other).any(is_over_tailscale));
    let nearby = ways.map(|(one, other)| to(one, other).any(|it| !is_over_tailscale(it)));
    prop_assert_eq!(linked[0], linked[1], "{:?}: linked on one side", names);
    let is_open = |index: usize| {
        let snapshot = &snapshots[index];
        let is_somewhere = !matches!(snapshot.whereabouts, Whereabouts::Between { .. });
        let has_it_on = together.all[index].system.has_tailscale_on;
        snapshot.sharing == Sharing::On && is_somewhere && has_it_on
    };
    let can_link = is_open(left) && is_open(right);
    prop_assert!(can_link || !linked[0], "{names:?} cannot be linked");

    let trusts = ways.map(|(one, other)| {
        let id = together.id(other);
        let mut elsewhere = snapshots[one].elsewhere.iter();
        let on_desk = status(&snapshots[one], &id);
        on_desk.is_some_and(|status| !matches!(status, ComputerStatus::Waiting(_)))
            || elsewhere.any(|far| far.computer.id == id)
    });
    // It dials where the other one told that it answers, however long ago that was.
    let dials = |way: usize| {
        let (one, other) = ways[way];
        trusts[way] && together.in_vain != Some(one) && together.knows_the_way(one, other)
    };
    if can_link && !nearby[0] && (dials(0) || dials(1)) {
        prop_assert_eq!(
            trusts[0],
            trusts[1],
            "{:?}: only one trusts the other",
            names
        );
        prop_assert!(linked[0], "{names:?} are not linked");
    }
    for (way, (one, other)) in ways.into_iter().enumerate() {
        let id = together.id(other);
        let mut elsewhere = snapshots[one].elsewhere.iter();
        let is_shown = elsewhere
            .any(|far| far.computer.id == id && matches!(far.reach, Reach::Tailscale { .. }));
        prop_assert_eq!(
            is_shown,
            linked[way] && !nearby[way],
            "{:?}: what is shown of the link",
            names
        );
        if linked[way] {
            let mut over_tailscale = to(one, other).filter(|it| is_over_tailscale(it));
            let said = over_tailscale.next().map(|it| it.remote_desktop);
            let there = together.all[other].system.remote_desktop;
            let there = there.map_or(RemoteDesktopThere::NotSaid, RemoteDesktopThere::Said);
            prop_assert_eq!(said, Some(there), "{:?}", names);
        }
    }
    Ok(())
}

/// What two computers are to each other is the same on both.
fn two_agree(
    together: &Together,
    snapshots: &[Snapshot],
    left: usize,
    right: usize,
) -> Result<(), TestCaseError> {
    let ways = [(left, right), (right, left)];
    let names = [NAMES[left], NAMES[right]];
    let is_open = |index: usize| {
        snapshots[index].sharing == Sharing::On
            && matches!(snapshots[index].whereabouts, Whereabouts::At { .. })
    };
    let can_meet = is_open(left)
        && is_open(right)
        && together.all[left].system.on == together.all[right].system.on;
    let connections = ways.map(|(one, other)| {
        let mut connections = snapshots[one].connections.iter();
        let other = fingerprint(NUMBERS[other]);
        connections.position(|connection| {
            connection.peer.fingerprint == other && !is_over_tailscale(connection)
        })
    });
    let is_connected = connections[0].is_some();
    prop_assert_eq!(
        is_connected,
        connections[1].is_some(),
        "{:?}: a connection on one side",
        names
    );
    prop_assert!(can_meet || !is_connected, "{names:?} cannot meet");

    let cards = ways.map(|(one, other)| card(&snapshots[one], &together.id(other)));
    // Whoever has the other on its desk dials it, however often that takes. One that is ignored is not dialed.
    let looks_for = |way: usize| {
        let (one, other) = ways[way];
        cards[way].is_some()
            && together.in_vain != Some(one)
            && !together.all[one].ignores.contains(&other)
    };
    if can_meet && (looks_for(0) || looks_for(1)) {
        prop_assert!(is_connected, "{names:?} stay apart");
    }

    let paired = cards.each_ref().map(|card| {
        card.as_ref()
            .is_some_and(|card| card.status == ComputerStatus::Connected)
    });
    prop_assert_eq!(
        paired[0],
        paired[1],
        "{:?}: paired on one side: {:?}",
        names,
        cards
    );
    for (way, (one, other)) in ways.into_iter().enumerate() {
        let asks = |index: usize, about: usize| {
            let ask = snapshots[index].pairing.as_ref();
            ask.is_some_and(|ask| ask.computer.id == together.id(about))
        };
        let there = status(&snapshots[other], &together.id(one));
        match cards[way].as_ref().map(|card| card.status) {
            Some(ComputerStatus::Connected) => {
                prop_assert!(
                    !asks(one, other),
                    "{names:?}: paired, and asked for the code"
                );
                let to = connections[way].map(|at| &snapshots[one].connections[at]);
                let to = to.expect("they are connected");
                prop_assert_eq!(to.input, InputStatus::Allowed, "{:?}", names);
                let said = together.all[other].system.remote_desktop;
                let said = said.map_or(RemoteDesktopThere::NotSaid, RemoteDesktopThere::Said);
                prop_assert_eq!(to.remote_desktop, said, "{:?}", names);
            }
            // Its code is asked for there, or the code there is asked for here. A second question waits for the first.
            Some(ComputerStatus::Waiting(_)) => prop_assert!(
                snapshots[one].pairing.is_some() || snapshots[other].pairing.is_some(),
                "{names:?}: a code that nobody asks for: {cards:?}"
            ),
            // Paired from before, and the other one waits for its code again, or has it at another place alone.
            Some(ComputerStatus::Offline) if is_connected => {
                let mut elsewhere = snapshots[other].elsewhere.iter();
                prop_assert!(
                    matches!(there, Some(ComputerStatus::Waiting(_)))
                        || elsewhere.any(|far| far.computer.id == together.id(one)),
                    "{names:?}: connected, and shown offline: {cards:?}"
                );
            }
            Some(ComputerStatus::Offline | ComputerStatus::ThisComputer) | None => {}
        }
    }
    if let ([Some(one), Some(other)], true) = (&cards, paired[0]) {
        let is_told = one.disagreement.is_some() && other.disagreement.is_some();
        prop_assert!(
            one.cell.mirrored() == other.cell || is_told,
            "the desks of {names:?} do not mirror each other: {cards:?}"
        );
        prop_assert!(one.arranger != other.arranger, "{names:?}: {cards:?}");
    }
    Ok(())
}

/// The pointer crosses to every paired computer beside one and comes back, a key pressed there is let go, and what is
/// copied reaches the paired computers alone.
fn works(together: &mut Together) -> Result<(), TestCaseError> {
    let count = together.all.len();
    for index in 0..count {
        together.all[index].is_blocked = false;
        together.take(Step::ReleaseKeys(index));
        together.take(Step::BringBack(index));
    }
    together.settle(3_000);
    let in_control = |together: &Together, index: usize| {
        let one: &One = &together.all[index];
        one.state.snapshot().in_control
    };
    let is_home = |together: &Together| {
        (0..count).all(|index| in_control(together, index) == InControl::Here)
            && together.all.iter().all(|one| one.down.is_empty())
    };
    prop_assert!(is_home(together), "the pointer does not come home");
    for from in 0..count {
        let desk = together.all[from].state.snapshot().desk;
        let paired: Vec<_> = desk
            .iter()
            .filter(|card| card.status == ComputerStatus::Connected)
            .map(|card| (together.position(&card.computer.id), card.cell))
            .collect();
        for (to, cell) in &paired {
            let beside = [((1, 1), Edge::Left), ((3, 1), Edge::Right)]
                .into_iter()
                .chain([((2, 0), Edge::Top), ((2, 2), Edge::Bottom)])
                .find(|((column, row), _)| Cell::new(*column, *row) == Some(*cell));
            let Some((_, edge)) = beside else {
                continue;
            };
            let names = [NAMES[from], NAMES[*to]];
            together.take(Step::Cross(from, edge));
            together.settle(300);
            let driven = InControl::Receiving {
                from: names[0].into(),
            };
            prop_assert_eq!(
                in_control(together, *to),
                driven,
                "{:?}: it does not cross",
                names
            );
            together.take(Step::Press(from, 0));
            together.settle(100);
            prop_assert_eq!(
                &together.all[*to].down,
                &[input(0, Press::Down)],
                "{:?}",
                names
            );
            // It comes back over the edge it came in, or by the release keys, which let go of the key too.
            if from < *to {
                together.take(Step::Press(from, 0));
                together.take(Step::Reach(*to, edge.opposite()));
            } else {
                together.take(Step::ReleaseKeys(from));
            }
            together.settle(300);
            prop_assert!(is_home(together), "{names:?}: it does not come back");
        }
        let copied = Copied::from_text(format!("copied on {from}"));
        together.apply(from, Msg::Copied(copied.clone()));
        together.settle(100);
        for to in together.others(from) {
            let is_there = together.all[to].pasted.as_ref() == Some(&copied);
            let is_paired = paired.iter().any(|(paired, _)| *paired == to);
            prop_assert_eq!(
                is_there,
                is_paired,
                "copied on {}: {}",
                NAMES[from],
                NAMES[to]
            );
        }
    }
    Ok(())
}

proptest! {
    // Rare crossings take many cases: some of what this found came once in 10,000. Those have tests of their own.
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn whatever_happens_the_computers_find_each_other_and_agree(case in case()) {
        let mut together = Together::new(&case);
        holds_always(&mut together)?;
        for step in case.steps {
            together.take(step);
            holds_always(&mut together)?;
        }
        for one in &mut together.all {
            one.system.refuses_input = false;
        }
        together.settle(6_000);
        // mDNS asks again and again, so a computer that is there is heard in the end.
        together.take(Step::Heard);
        // Whoever did not answer over Tailscale is tried again after a minute.
        together.settle(75_000);
        for one in &mut together.all {
            one.said = 0;
        }
        together.settle(12_000);
        holds_always(&mut together)?;
        holds_in_the_end(&together)?;
        works(&mut together)?;
    }
}
