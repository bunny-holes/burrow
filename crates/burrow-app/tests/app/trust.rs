//! Whatever is said and done, and in whatever order: nobody is trusted without its code or its key, and nothing is
//! shared but at a place with a computer that is (#126, #135). `update` only.
//!
//! A computer is vouched for once the transport said the code matched, on either end, or once the user said yes to its
//! key. The checks after each step know nothing else of how the core decides.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::LazyLock;

use burrow_app::port::transport::{
    ConnectionId, Direction, KeyExchange, Message, Pairing, Peer, Trust, Typed, Verdict,
};
use burrow_app::{ComputerStatus, Effect, Msg, Snapshot, State, update};
use burrow_domain::{
    Along, Arranger, Cell, Computer, ComputerId, ComputerKey, Copied, Edge, Input, InputStatus,
    KeptPlaces, Mark, Nearby, PlaceId, PlaceName, Placed, Whereabouts,
};
use burrow_testkit::build::{
    at, computer_with_fingerprint, fingerprint, kept_place, network, pairing_code, port,
};
use proptest::prelude::*;

const STUDIO: u8 = 5;
/// Paired at an earlier start.
const MINI: u8 = 3;
/// One smaller and two larger fingerprints than studio's: of two that place each other, that decides.
const OTHERS: [u8; 4] = [MINI, 4, 8, 9];

#[derive(Clone, Copy, Debug)]
enum Says {
    Pair { cell: Cell, trusts: bool },
    Accepted,
    Taken(Cell),
    Decline,
    Unpair,
    Enter,
    Moves,
}

/// What may happen. A computer is one of `OTHERS`, and its connection has its number.
#[derive(Clone, Copy, Debug)]
enum Step {
    NetworkLeft,
    NetworkSettled(Option<u8>),
    Hear(u8),
    Lose(u8),
    Stand(u8),
    Close(u8),
    Say(u8, Says),
    Clipboard(u8),
    CodeTypedThere(u8, Verdict),
    TypeCode(u8, Verdict),
    DeclineToPair(u8),
    Place(u8, Cell),
    UndoPlace(u8),
    EndPairing(u8),
    Ignore(u8),
    Restore(u8),
    Move(u8, Cell),
    MakePlace(u8, u8),
    JoinPlace(u8, u32),
    ForgetNetwork(u8),
    ForgetPlace(u32),
    PasteKey(u8),
    TrustPastedKey,
    StopSharing,
    StartSharing,
}

/// What a case is made of. Three of four begin at a place, for nothing is shared anywhere else. Most of what happens
/// happens to two computers, and more of it to the first: what makes one trusted takes several steps with the same, and
/// one that is taken for another takes several with both.
fn steps() -> impl Strategy<Value = Vec<Step>> {
    let home = proptest::option::weighted(0.75, Just(Step::NetworkSettled(Some(1))));
    let then = (other(), other())
        .prop_flat_map(|(one, two)| proptest::collection::vec(step(one, two), 1..90));
    (home, then).prop_map(|(home, then)| home.into_iter().chain(then).collect())
}

fn other() -> impl Strategy<Value = u8> {
    prop::sample::select(&OTHERS[..])
}

fn mostly(one: u8, two: u8) -> impl Strategy<Value = u8> {
    prop_oneof![3 => Just(one), 2 => Just(two), 1 => other()]
}

fn cell() -> impl Strategy<Value = Cell> {
    (0u8..5, 0u8..3).prop_map(|(column, row)| Cell::new(column, row).expect("on the board"))
}

fn verdict() -> impl Strategy<Value = Verdict> {
    prop_oneof![Just(Verdict::Right), Just(Verdict::Wrong)]
}

fn says() -> impl Strategy<Value = Says> {
    prop_oneof![
        4 => (cell(), any::<bool>()).prop_map(|(cell, trusts)| Says::Pair { cell, trusts }),
        4 => Just(Says::Accepted),
        1 => cell().prop_map(Says::Taken),
        1 => Just(Says::Decline),
        1 => Just(Says::Unpair),
        1 => Just(Says::Enter),
        1 => Just(Says::Moves),
    ]
}

fn step(one: u8, two: u8) -> impl Strategy<Value = Step> {
    let other = || mostly(one, two);
    prop_oneof![
        1 => Just(Step::NetworkLeft),
        2 => proptest::option::weighted(0.9, 1u8..4).prop_map(Step::NetworkSettled),
        4 => other().prop_map(Step::Hear),
        1 => other().prop_map(Step::Lose),
        6 => other().prop_map(Step::Stand),
        1 => other().prop_map(Step::Close),
        8 => (other(), says()).prop_map(|(other, says)| Step::Say(other, says)),
        1 => other().prop_map(Step::Clipboard),
        5 => (other(), verdict()).prop_map(|(other, verdict)| Step::CodeTypedThere(other, verdict)),
        5 => (other(), verdict()).prop_map(|(other, verdict)| Step::TypeCode(other, verdict)),
        1 => other().prop_map(Step::DeclineToPair),
        6 => (other(), cell()).prop_map(|(other, cell)| Step::Place(other, cell)),
        1 => other().prop_map(Step::UndoPlace),
        1 => other().prop_map(Step::EndPairing),
        1 => other().prop_map(Step::Ignore),
        1 => other().prop_map(Step::Restore),
        1 => (other(), cell()).prop_map(|(other, cell)| Step::Move(other, cell)),
        2 => (1u8..4, 0u8..3).prop_map(|(network, name)| Step::MakePlace(network, name)),
        2 => (1u8..4, 1u32..5).prop_map(|(network, place)| Step::JoinPlace(network, place)),
        1 => (1u8..4).prop_map(Step::ForgetNetwork),
        1 => (1u32..5).prop_map(Step::ForgetPlace),
        1 => other().prop_map(Step::PasteKey),
        1 => Just(Step::TrustPastedKey),
        1 => Just(Step::StopSharing),
        1 => Just(Step::StartSharing),
    ]
}

/// Made once: writing a fingerprint out as an id takes longer than most of what the core does with it.
static COMPUTERS: LazyLock<[Computer; 10]> = LazyLock::new(|| {
    let numbers = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
    numbers.map(|number| computer_with_fingerprint(number, &format!("c{number}")))
});

fn computer(number: u8) -> Computer {
    COMPUTERS[usize::from(number)].clone()
}

fn id(number: u8) -> ComputerId {
    computer(number).id
}

fn connection(number: u8) -> ConnectionId {
    ConnectionId::new(number.into())
}

fn address(number: u8) -> SocketAddr {
    SocketAddr::from(([192, 0, 2, number], 24801))
}

fn said(number: u8, says: Says) -> Msg {
    let Computer { name, os, .. } = computer(number);
    let message = match says {
        Says::Pair { cell, trusts } => Message::Pair {
            name,
            os,
            cell,
            trust: if trusts {
                Trust::Given
            } else {
                Trust::WaitsForCode
            },
        },
        Says::Accepted => Message::Accepted,
        Says::Taken(cell) => Message::Taken { cell, by: name },
        Says::Decline => Message::Decline,
        Says::Unpair => Message::Unpair,
        Says::Enter => Message::Enter {
            edge: Edge::Left,
            along: Along::MIDDLE,
        },
        Says::Moves => Message::Input(Input::Motion { dx: 1.0, dy: 0.0 }),
    };
    Msg::Received {
        connection: connection(number),
        message,
    }
}

fn checked(number: u8, typed: Typed, verdict: Verdict) -> Msg {
    Msg::CodeChecked {
        connection: connection(number),
        typed,
        verdict,
    }
}

struct Studio {
    state: State,
    /// Who is vouched for now.
    vouched: BTreeSet<u8>,
}

impl Studio {
    fn new() -> Self {
        let mini = Placed {
            computer: computer(MINI),
            cell: Cell::new(3, 1).expect("on the board"),
            arranger: Arranger::ThisComputer,
        };
        let mut studio = Self {
            state: State::new(computer(STUDIO), fingerprint(STUDIO)),
            vouched: BTreeSet::from([MINI]),
        };
        let kept = KeptPlaces {
            places: vec![kept_place("Home", Mark::Steps, &[1], vec![mini])],
            ..KeptPlaces::default()
        };
        for msg in [
            Msg::Started,
            Msg::PlacesRecalled(Ok(kept)),
            Msg::InputChecked(InputStatus::Allowed),
        ] {
            studio.apply(msg);
        }
        studio
    }

    fn apply(&mut self, msg: Msg) -> Vec<Effect> {
        let mut effects = Vec::new();
        let _ = update(&mut self.state, at(60), msg, &mut effects);
        // The loop answers this at once.
        if effects
            .iter()
            .any(|effect| matches!(effect, Effect::Listen { .. }))
        {
            let _ = update(
                &mut self.state,
                at(60),
                Msg::Listening(port(24800)),
                &mut effects,
            );
        }
        effects
    }

    fn take(&mut self, step: Step) -> Vec<Effect> {
        match step {
            Step::NetworkLeft => self.apply(Msg::NetworkLeft),
            Step::NetworkSettled(on) => self.apply(Msg::NetworkSettled(on.map(network))),
            Step::Hear(number) => self.apply(Msg::NearbyHeard(Nearby {
                computer: computer(number),
                addresses: vec![address(number)],
            })),
            Step::Lose(number) => self.apply(Msg::NearbyGone(id(number))),
            Step::Stand(number) => {
                let stands = self.apply(Msg::Connected {
                    connection: connection(number),
                    peer: Peer {
                        fingerprint: fingerprint(number),
                        key_exchange: KeyExchange::PostQuantum,
                        code: pairing_code(0),
                    },
                    direction: Direction::Dialed,
                    address: address(number),
                });
                let able = Message::Access(InputStatus::Allowed);
                let _ = self.apply(Msg::Received {
                    connection: connection(number),
                    message: able,
                });
                stands
            }
            Step::Close(number) => self.apply(Msg::ConnectionClosed(connection(number))),
            Step::Say(number, says) => self.apply(said(number, says)),
            Step::Clipboard(number) => self.apply(Msg::ClipboardReceived {
                connection: connection(number),
                copied: Copied::from_text("copied there"),
            }),
            Step::CodeTypedThere(number, verdict) => {
                self.vouch(number, verdict);
                self.apply(checked(number, Typed::There, verdict))
            }
            // The transport has a verdict only on a code the core sent it.
            Step::TypeCode(number, verdict) => {
                let sent = self.apply(Msg::EnterPairingCode {
                    computer: id(number),
                    code: pairing_code(1),
                    replacing: None,
                });
                if !sent
                    .iter()
                    .any(|effect| matches!(effect, Effect::CheckCode { .. }))
                {
                    return sent;
                }
                self.vouch(number, verdict);
                self.apply(checked(number, Typed::Here, verdict))
            }
            Step::DeclineToPair(number) => self.apply(Msg::DeclinePairing(id(number))),
            Step::Place(number, cell) => self.apply(Msg::Place {
                computer: id(number),
                cell,
            }),
            Step::UndoPlace(number) => self.apply(Msg::UndoPlace(id(number))),
            Step::EndPairing(number) => {
                self.vouched.remove(&number);
                self.apply(Msg::EndPairing(id(number)))
            }
            Step::Ignore(number) => self.apply(Msg::Ignore(id(number))),
            Step::Restore(number) => self.apply(Msg::Restore(id(number))),
            Step::Move(number, cell) => self.apply(Msg::Move {
                computer: id(number),
                cell,
            }),
            Step::MakePlace(on, name) => {
                let mark = self.state.snapshot().suggested_mark;
                self.apply(Msg::MakePlace {
                    network: network(on),
                    name: PlaceName::from_typed(&format!("Place {name}")).expect("letters"),
                    mark,
                })
            }
            Step::JoinPlace(on, place) => self.apply(Msg::JoinPlace {
                network: network(on),
                place: PlaceId::new(place),
            }),
            Step::ForgetNetwork(on) => self.apply(Msg::ForgetNetwork(network(on))),
            Step::ForgetPlace(place) => self.apply(Msg::ForgetPlace(PlaceId::new(place))),
            Step::PasteKey(number) => {
                let key = ComputerKey::of(&computer(number), fingerprint(number));
                self.apply(Msg::KeyPasted(Some(key)))
            }
            Step::TrustPastedKey => {
                // The key the window asks about is the one the user says yes to.
                if let Some(asked) = self.state.snapshot().trusting {
                    let shown = |&number: &u8| fingerprint(number) == asked.key.fingerprint;
                    self.vouched.extend(OTHERS.into_iter().filter(shown));
                }
                self.apply(Msg::TrustPastedKey)
            }
            Step::StopSharing => self.apply(Msg::StopSharing),
            Step::StartSharing => self.apply(Msg::StartSharing),
        }
    }

    fn vouch(&mut self, number: u8, verdict: Verdict) {
        if verdict == Verdict::Right {
            self.vouched.insert(number);
        }
    }

    fn is_vouched(&self, computer: &Computer) -> bool {
        self.vouched.iter().any(|&number| computer.id == id(number))
    }

    /// The computer at the other end of a connection, while it is on the desk here and paired.
    fn shares_on(&self, snapshot: &Snapshot, on: ConnectionId) -> bool {
        OTHERS
            .into_iter()
            .filter(|&number| connection(number) == on && self.vouched.contains(&number))
            .any(|number| {
                snapshot.desk.iter().any(|card| {
                    card.computer.id == id(number) && card.status == ComputerStatus::Connected
                })
            })
    }
}

/// Takes the steps, and after each looks at what is shown, kept and shared.
fn holds(steps: Vec<Step>) -> Result<(), TestCaseError> {
    let mut studio = Studio::new();
    for step in steps {
        let effects = studio.take(step);
        let snapshot = studio.state.snapshot();

        let shown = snapshot
            .elsewhere
            .iter()
            .map(|far| &far.computer)
            .chain(snapshot.places.iter().flat_map(|place| &place.computers));
        for computer in shown {
            prop_assert!(
                studio.is_vouched(computer),
                "{step:?}: {computer:?} is listed"
            );
        }
        for card in &snapshot.desk {
            prop_assert!(
                card.status != ComputerStatus::Connected || studio.is_vouched(&card.computer),
                "{step:?}: {:?} is paired",
                card.computer
            );
        }
        let at_a_place = matches!(snapshot.whereabouts, Whereabouts::At { .. });
        prop_assert!(at_a_place || snapshot.connections.is_empty() && snapshot.shelf.is_empty());
        for effect in &effects {
            match effect {
                Effect::KeepPlaces(kept) => {
                    let on_desks = kept.places.iter().flat_map(|place| &place.computers);
                    let trusted = on_desks
                        .map(|placed| &placed.computer)
                        .chain(&kept.unplaced);
                    for computer in trusted {
                        prop_assert!(
                            studio.is_vouched(computer),
                            "{step:?}: {computer:?} is kept"
                        );
                    }
                }
                Effect::SetPairing {
                    connection: on,
                    pairing: Pairing::OnDesk,
                } => {
                    prop_assert!(studio.shares_on(&snapshot, *on), "{step:?}: {on:?}");
                }
                Effect::Enter { .. } | Effect::Emulate(_) | Effect::WriteClipboard(_) => {
                    prop_assert!(
                        snapshot
                            .desk
                            .iter()
                            .any(|card| card.status == ComputerStatus::Connected),
                        "{step:?}: {effect:?}"
                    );
                }
                Effect::Listen { .. }
                | Effect::StartDiscovery { .. }
                | Effect::Connect(_)
                | Effect::StartClipboard => {
                    prop_assert!(at_a_place, "{step:?}: {effect:?}");
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// What the cases below found once.
#[test]
fn what_got_a_computer_trusted_before_does_not_now() -> Result<(), TestCaseError> {
    let corner = |column| Cell::new(column, 0).expect("on the board");
    let home = Step::NetworkSettled(Some(1));
    let pair = Says::Pair {
        cell: corner(0),
        trusts: true,
    };
    for steps in [
        vec![home, Step::Hear(4), Step::Place(4, corner(4))],
        vec![home, Step::Stand(4), Step::Say(4, pair)],
        vec![
            home,
            home,
            Step::PasteKey(4),
            Step::NetworkLeft,
            Step::PasteKey(8),
            home,
            Step::TrustPastedKey,
        ],
    ] {
        holds(steps)?;
    }
    Ok(())
}

proptest! {
    // Rules of the core were broken on purpose, one at a time. Most of what shows with one computer is noticed within some
    // hundred cases, so 2000 do not miss it. One computer taken for another shows in 200 to 2000. So the rarest of that
    // have tests of their own, with two that wait or ask (`places`, `keys`).
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn nobody_is_trusted_without_a_code_or_a_key_and_nothing_is_shared_outside(
        steps in steps()
    ) {
        holds(steps)?;
    }
}
