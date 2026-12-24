//! Pairing without the code (#73): a key pasted or given in a terminal, and keys swapped over SSH. `update` only; the
//! SSH runs are messages here, as the remote port would send them. This computer is studio, fingerprint 5; air is 8
//! and mini is 3. Old air is 9: air under a key it had before, with air's name and system.

use std::net::SocketAddr;

use burrow_app::port::commands::{Answer, Command, CommandId, Refusal, Trusted};
use burrow_app::port::remote::{self, Host};
use burrow_app::port::transport::{ConnectionId, Direction, KeyExchange, Message, Peer, Trust};
use burrow_app::{
    Changed, ComputerStatus, Disagreement, Effect, Msg, State, Toast, TrustAsk, update,
};
use burrow_domain::{Arranger, Cell, Computer, ComputerKey, Nearby, Placed};
use burrow_testkit::build::{at, computer_with_fingerprint, fingerprint, pairing_code, port};

const STUDIO: u8 = 5;
const AIR: u8 = 8;
const MINI: u8 = 3;
const OLD_AIR: u8 = 9;

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn studio() -> Computer {
    computer_with_fingerprint(STUDIO, "studio")
}

fn air() -> Computer {
    computer_with_fingerprint(AIR, "air")
}

fn mini() -> Computer {
    computer_with_fingerprint(MINI, "mini")
}

fn old_air() -> Computer {
    computer_with_fingerprint(OLD_AIR, "air")
}

fn key_of(computer: &Computer, n: u8) -> ComputerKey {
    ComputerKey::of(computer, fingerprint(n))
}

fn placed(computer: Computer, cell: Cell, arranger: Arranger) -> Placed {
    Placed {
        computer,
        cell,
        arranger,
    }
}

fn studio_placed() -> Placed {
    placed(studio(), Cell::MIDDLE, Arranger::ThisComputer)
}

fn host(name: &str) -> Host {
    Host::from_claim(name).expect("a test host is valid")
}

fn apply(state: &mut State, msg: Msg) -> (Changed, Vec<Effect>) {
    let mut effects = Vec::new();
    let changed = update(state, at(30), msg, &mut effects);
    effects.retain(|effect| {
        !matches!(
            effect,
            Effect::WatchEdges(_)
                | Effect::Send {
                    message: Message::Access(_),
                    ..
                }
        )
    });
    (changed, effects)
}

/// Studio, started and listening, with `desk` kept by an earlier start and `hosts` in the user's SSH config.
fn with(desk: Vec<Placed>, hosts: &[&str]) -> State {
    let mut state = State::new(studio(), fingerprint(STUDIO));
    let mut effects = Vec::new();
    for msg in [
        Msg::Started,
        Msg::Listening(port(24800)),
        Msg::DeskRecalled(Ok(desk)),
        Msg::SshHosts(hosts.iter().map(|name| host(name)).collect()),
    ] {
        let _ = update(&mut state, at(0), msg, &mut effects);
    }
    state
}

fn started() -> State {
    with(vec![studio_placed()], &[])
}

fn address() -> SocketAddr {
    "192.168.0.40:24801"
        .parse()
        .expect("a test address is an IP and a port")
}

fn heard(computer: Computer) -> Msg {
    Msg::NearbyHeard(Nearby {
        computer,
        addresses: vec![address()],
    })
}

fn stood(number: u64, other: u8) -> Msg {
    Msg::Connected {
        connection: ConnectionId::new(number),
        peer: Peer {
            fingerprint: fingerprint(other),
            key_exchange: KeyExchange::PostQuantum,
            code: pairing_code(482_913),
        },
        direction: Direction::Dialed,
        address: address(),
    }
}

fn received(number: u64, message: Message) -> Msg {
    Msg::Received {
        connection: ConnectionId::new(number),
        message,
    }
}

fn send(number: u64, message: Message) -> Effect {
    Effect::Send {
        connection: ConnectionId::new(number),
        message,
    }
}

/// What studio says to a computer it arranges: where that one stands on studio's desk.
fn told_where(number: u64, cell: Cell) -> Effect {
    send(
        number,
        Message::Pair {
            name: studio().name,
            os: studio().os,
            cell,
            trust: Trust::Given,
        },
    )
}

/// `from`, which trusts studio by its key, has it at `cell` of its desk and arranges the two.
fn pair(number: u64, from: &Computer, cell: Cell) -> Msg {
    pair_as(number, from, cell, Trust::Given)
}

fn pair_as(number: u64, from: &Computer, cell: Cell, trust: Trust) -> Msg {
    received(
        number,
        Message::Pair {
            name: from.name.clone(),
            os: from.os,
            cell,
            trust,
        },
    )
}

fn command(number: u64, asked: Command) -> Msg {
    Msg::Command {
        command: CommandId::new(number),
        asked,
    }
}

fn trust(key: ComputerKey, at: Option<Cell>, replace: bool) -> Command {
    Command::Trust { key, at, replace }
}

fn answer(number: u64, answer: Answer) -> Effect {
    Effect::Answer {
        command: CommandId::new(number),
        answer,
    }
}

fn status_of(state: &State, computer: &Computer) -> Option<ComputerStatus> {
    state
        .snapshot()
        .desk
        .iter()
        .find(|on_desk| on_desk.computer.id == computer.id)
        .map(|on_desk| on_desk.status)
}

fn toast(state: &State) -> Option<Toast> {
    state.snapshot().toast.map(|shown| shown.toast)
}

fn desk(state: &State) -> Vec<Placed> {
    state
        .snapshot()
        .desk
        .into_iter()
        .map(|on_desk| placed(on_desk.computer, on_desk.cell, on_desk.arranger))
        .collect()
}

#[test]
fn opened_again_the_desk_window_comes_forward() {
    let mut state = started();

    let (changed, effects) = apply(&mut state, command(1, Command::Show));

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, [Effect::BringForward, answer(1, Answer::Shown)]);
}

#[test]
fn a_terminal_gets_this_computers_key() {
    let mut state = started();

    let (changed, effects) = apply(&mut state, command(1, Command::Key));

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, [answer(1, Answer::Key(key_of(&studio(), STUDIO)))]);
}

#[test]
fn a_pasted_key_is_asked_about_before_it_is_trusted() {
    let mut state = started();

    let (changed, effects) = apply(&mut state, Msg::KeyPasted(Some(key_of(&air(), AIR))));

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, [], "nothing is trusted yet");
    assert_eq!(
        state.snapshot().trusting,
        Some(TrustAsk {
            key: key_of(&air(), AIR),
            namesake: None,
        })
    );
    assert_eq!(desk(&state), [studio_placed()]);
}

#[test]
fn yes_to_a_pasted_key_places_its_computer_beside_this_one_which_arranges_the_two() {
    let mut state = started();
    let _ = apply(&mut state, Msg::KeyPasted(Some(key_of(&air(), AIR))));

    let (changed, effects) = apply(&mut state, Msg::TrustPastedKey);

    assert_eq!(changed, Changed::Yes);
    let with_air = vec![
        studio_placed(),
        placed(air(), cell(3, 1), Arranger::ThisComputer),
    ];
    assert_eq!(effects, [Effect::KeepDesk(with_air.clone())]);
    assert_eq!(desk(&state), with_air);
    assert_eq!(state.snapshot().trusting, None);
    assert_eq!(
        toast(&state),
        Some(Toast::Trusted {
            computer: air(),
            how: Trusted::Placed(cell(3, 1)),
        })
    );
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Offline));
}

#[test]
fn no_to_a_pasted_key_forgets_it() {
    let mut state = started();
    let _ = apply(&mut state, Msg::KeyPasted(Some(key_of(&air(), AIR))));

    let (changed, effects) = apply(&mut state, Msg::ForgetPastedKey);

    assert_eq!(changed, Changed::Yes);
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().trusting, None);
    assert_eq!(desk(&state), [studio_placed()]);
}

#[test]
fn pasted_text_that_is_no_key_or_this_computers_own_says_so_and_asks_nothing() {
    let mut state = started();

    let _ = apply(&mut state, Msg::KeyPasted(None));
    assert_eq!(toast(&state), Some(Toast::NotAKey));

    let _ = apply(&mut state, Msg::KeyPasted(Some(key_of(&studio(), STUDIO))));
    assert_eq!(toast(&state), Some(Toast::Refused(Refusal::OwnKey)));

    assert_eq!(state.snapshot().trusting, None);
    assert_eq!(desk(&state), [studio_placed()]);
}

#[test]
fn a_pasted_fingerprint_alone_takes_the_name_its_computer_is_heard_with() {
    let mut state = started();
    let _ = apply(&mut state, heard(air()));

    let alone = ComputerKey::parse(&fingerprint(AIR).to_string()).expect("a fingerprint is a key");
    let _ = apply(&mut state, Msg::KeyPasted(Some(alone)));

    assert_eq!(
        state.snapshot().trusting.map(|asked| asked.key),
        Some(key_of(&air(), AIR))
    );
}

#[test]
fn a_key_trusted_while_its_computer_is_connected_tells_it_where_it_stands() {
    let mut state = started();
    let _ = apply(&mut state, heard(air()));
    let _ = apply(&mut state, stood(1, AIR));

    let (changed, effects) = apply(
        &mut state,
        command(7, trust(key_of(&air(), AIR), None, false)),
    );

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(3, 1), Arranger::ThisComputer)
            ]),
            Effect::ExpectCode(ConnectionId::new(1)),
            told_where(1, cell(3, 1)),
            answer(
                7,
                Answer::Trusted {
                    computer: air(),
                    how: Trusted::Placed(cell(3, 1)),
                }
            ),
        ]
    );
    assert!(
        matches!(status_of(&state, &air()), Some(ComputerStatus::Waiting(_))),
        "it waits until air has studio too, by its code or its key"
    );
}

#[test]
fn a_heard_computer_whose_key_is_trusted_is_dialed() {
    let mut state = started();
    let _ = apply(&mut state, heard(air()));
    // Dialed when heard; that dial reached no Burrow.
    let _ = apply(
        &mut state,
        Msg::Unreachable {
            address: address(),
            reason: "timed out".into(),
        },
    );

    let (_, effects) = apply(
        &mut state,
        command(1, trust(key_of(&air(), AIR), None, false)),
    );

    assert!(effects.contains(&Effect::Connect(address())), "{effects:?}");
}

#[test]
fn trusting_the_key_of_a_computer_that_trusts_this_one_answers_it_as_its_code_would() {
    let mut state = started();
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));
    assert!(state.snapshot().pairing.is_some(), "air asks for its code");

    let (changed, effects) = apply(
        &mut state,
        command(2, trust(key_of(&air(), AIR), None, false)),
    );

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(1, 1), Arranger::Other)
            ]),
            send(1, Message::Accepted),
            answer(
                2,
                Answer::Trusted {
                    computer: air(),
                    how: Trusted::Followed(cell(1, 1)),
                }
            ),
            Effect::TakeClipboards(ConnectionId::new(1)),
        ]
    );
    assert_eq!(state.snapshot().pairing, None);
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

/// Air's user placed studio and waits for the code. Studio's user gives air's key instead, which proves air to studio,
/// but nothing proves studio to air.
#[test]
fn a_key_given_for_a_computer_that_waits_for_its_code_leaves_its_question_standing() {
    let mut state = started();
    let _ = apply(&mut state, stood(1, AIR));
    let waits = Trust::WaitsForCode;
    let _ = apply(&mut state, pair_as(1, &air(), cell(3, 1), waits));

    let (_, effects) = apply(
        &mut state,
        command(2, trust(key_of(&air(), AIR), None, false)),
    );

    let kept = Effect::KeepDesk(vec![
        studio_placed(),
        placed(air(), cell(1, 1), Arranger::Other),
    ]);
    let answered = Answer::Trusted {
        computer: air(),
        how: Trusted::Followed(cell(1, 1)),
    };
    assert_eq!(effects, [kept, answer(2, answered)]);
    assert!(
        state.snapshot().pairing.is_some(),
        "the code can still be typed"
    );
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Offline));

    // Once air's user gives studio's key there, air says so, and no code is needed any more.
    let (changed, effects) = apply(&mut state, pair(1, &air(), cell(3, 1)));

    assert_eq!(changed, Changed::Yes);
    assert!(effects.contains(&send(1, Message::Accepted)), "{effects:?}");
    assert_eq!(state.snapshot().pairing, None);
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

#[test]
fn the_key_of_a_computer_that_waits_for_its_code_stands_for_the_code() {
    let mut state = waiting_for_air();

    let _ = apply(&mut state, Msg::KeyPasted(Some(key_of(&air(), AIR))));
    assert!(
        state.snapshot().trusting.is_some(),
        "it is asked about first"
    );
    let (_, effects) = apply(&mut state, Msg::TrustPastedKey);

    let kept = Effect::KeepDesk(vec![
        studio_placed(),
        placed(air(), cell(3, 1), Arranger::ThisComputer),
    ]);
    let expected = Effect::ExpectCode(ConnectionId::new(1));
    assert_eq!(effects, [kept, expected, told_where(1, cell(3, 1))]);
    assert_eq!(
        toast(&state),
        Some(Toast::Trusted {
            computer: air(),
            how: Trusted::Placed(cell(3, 1)),
        })
    );
    let _ = apply(&mut state, received(1, Message::Accepted));
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

#[test]
fn a_key_with_its_cell_follows_the_computer_that_arranges_the_two_and_pairs_when_it_connects() {
    let mut state = started();

    let (_, effects) = apply(
        &mut state,
        command(1, trust(key_of(&air(), AIR), Some(cell(3, 1)), false)),
    );

    let following = vec![studio_placed(), placed(air(), cell(1, 1), Arranger::Other)];
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(following.clone()),
            answer(
                1,
                Answer::Trusted {
                    computer: air(),
                    how: Trusted::Followed(cell(1, 1)),
                }
            ),
        ]
    );
    assert_eq!(desk(&state), following);

    let (_, greeted) = apply(&mut state, stood(1, AIR));
    assert_eq!(greeted, [send(1, Message::Accepted)]);
    let _ = apply(&mut state, pair(1, &air(), cell(3, 1)));
    assert_eq!(status_of(&state, &air()), Some(ComputerStatus::Connected));
}

#[test]
fn a_key_whose_mirrored_cell_is_taken_stands_elsewhere_and_the_desks_say_they_disagree() {
    let mut state = with(
        vec![
            studio_placed(),
            placed(mini(), cell(1, 1), Arranger::ThisComputer),
        ],
        &[],
    );

    let _ = apply(
        &mut state,
        command(1, trust(key_of(&air(), AIR), Some(cell(3, 1)), false)),
    );

    let air_here = desk(&state)
        .into_iter()
        .find(|placed| placed.computer == air())
        .expect("air is on the desk");
    assert_ne!(air_here.cell, cell(1, 1), "mini keeps its cell");
    let on_desk = state
        .snapshot()
        .desk
        .into_iter()
        .find(|on_desk| on_desk.computer == air())
        .expect("air is on the desk");
    assert_eq!(
        on_desk.disagreement,
        Some(Disagreement::Here { by: mini() })
    );

    let (_, greeted) = apply(&mut state, stood(1, AIR));
    let _ = greeted;
    let (_, effects) = apply(&mut state, pair(1, &air(), cell(3, 1)));
    assert!(
        effects.contains(&send(
            1,
            Message::Taken {
                cell: cell(3, 1),
                by: mini().name,
            }
        )),
        "air hears that mini stands where it asked: {effects:?}"
    );
}

#[test]
fn a_key_replaces_the_computer_of_the_same_name_only_when_the_user_says_so() {
    let desk_with_old_air = vec![
        studio_placed(),
        placed(old_air(), cell(3, 1), Arranger::ThisComputer),
    ];

    let mut kept = with(desk_with_old_air.clone(), &[]);
    let _ = apply(
        &mut kept,
        command(1, trust(key_of(&air(), AIR), None, false)),
    );
    assert!(
        desk(&kept)
            .iter()
            .any(|placed| placed.computer == old_air())
    );
    assert!(desk(&kept).iter().any(|placed| placed.computer == air()));

    let mut replaced = with(desk_with_old_air, &[]);
    let _ = apply(
        &mut replaced,
        command(1, trust(key_of(&air(), AIR), None, true)),
    );
    assert_eq!(
        desk(&replaced),
        [
            studio_placed(),
            placed(air(), cell(3, 1), Arranger::ThisComputer)
        ],
        "the new key takes the old one's cell"
    );
}

#[test]
fn a_pasted_key_with_a_namesake_on_the_desk_says_so_and_yes_replaces_it() {
    let mut state = with(
        vec![
            studio_placed(),
            placed(old_air(), cell(3, 1), Arranger::ThisComputer),
        ],
        &[],
    );
    let _ = apply(&mut state, Msg::KeyPasted(Some(key_of(&air(), AIR))));
    assert_eq!(
        state.snapshot().trusting.and_then(|asked| asked.namesake),
        Some(old_air())
    );

    let _ = apply(&mut state, Msg::TrustPastedKey);

    assert_eq!(
        desk(&state),
        [
            studio_placed(),
            placed(air(), cell(3, 1), Arranger::ThisComputer)
        ]
    );
}

#[test]
fn a_key_already_on_the_desk_changes_nothing() {
    let on_desk = vec![
        studio_placed(),
        placed(air(), cell(4, 1), Arranger::ThisComputer),
    ];
    let mut state = with(on_desk.clone(), &[]);

    let (changed, effects) = apply(
        &mut state,
        command(1, trust(key_of(&air(), AIR), None, false)),
    );

    assert_eq!(changed, Changed::Yes);
    assert_eq!(
        effects,
        [answer(
            1,
            Answer::Trusted {
                computer: air(),
                how: Trusted::AlreadyOnDesk,
            }
        )]
    );
    assert_eq!(desk(&state), on_desk);
}

#[test]
fn this_computers_own_key_and_a_full_desk_are_refused() {
    let full: Vec<Placed> = std::iter::once(studio_placed())
        .chain(
            (0..3)
                .flat_map(|row| (0..5).map(move |column| cell(column, row)))
                .filter(|cell| *cell != Cell::MIDDLE)
                .zip(20..)
                .map(|(cell, n)| {
                    placed(
                        computer_with_fingerprint(n, &format!("pc-{n}")),
                        cell,
                        Arranger::ThisComputer,
                    )
                }),
        )
        .collect();
    let mut state = with(full, &[]);

    let (_, own) = apply(
        &mut state,
        command(1, trust(key_of(&studio(), STUDIO), None, false)),
    );
    let (_, full) = apply(
        &mut state,
        command(2, trust(key_of(&air(), AIR), None, false)),
    );

    assert_eq!(own, [answer(1, Answer::Refused(Refusal::OwnKey))]);
    assert_eq!(full, [answer(2, Answer::Refused(Refusal::DeskFull))]);
}

/// Studio's user placed air, which is connected and waits for its code, and air's name is a host of the SSH config.
fn waiting_for_air() -> State {
    let mut state = with(vec![studio_placed()], &["mini", "Air"]);
    let _ = apply(&mut state, heard(air()));
    let _ = apply(&mut state, stood(1, AIR));
    let _ = apply(
        &mut state,
        Msg::Place {
            computer: air().id,
            cell: cell(3, 1),
        },
    );
    state
}

#[test]
fn a_card_shows_the_host_of_the_ssh_config_with_its_name() {
    let state = waiting_for_air();

    let hosts: Vec<_> = state
        .snapshot()
        .desk
        .into_iter()
        .map(|on_desk| (on_desk.computer.name.to_string(), on_desk.ssh_host))
        .collect();

    assert_eq!(
        hosts,
        [
            ("studio".to_owned(), None),
            ("air".to_owned(), Some(host("Air")))
        ]
    );
}

#[test]
fn pairing_over_ssh_fetches_the_cards_key_then_asks_the_other_burrow_to_trust_this_one() {
    let mut state = waiting_for_air();

    let (_, effects) = apply(
        &mut state,
        Msg::PairOverSsh {
            computer: air().id,
            replace: false,
        },
    );
    assert_eq!(effects, [Effect::FetchRemoteKey(host("Air"))]);
    assert_eq!(state.snapshot().pairing_over_ssh, Some(host("Air")));

    let (_, effects) = apply(
        &mut state,
        Msg::RemoteKeyHeard {
            host: host("Air"),
            key: Ok(key_of(&air(), AIR)),
        },
    );
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(3, 1), Arranger::ThisComputer)
            ]),
            Effect::ExpectCode(ConnectionId::new(1)),
            told_where(1, cell(3, 1)),
            Effect::Introduce {
                host: host("Air"),
                key: key_of(&studio(), STUDIO),
                at: Some(cell(3, 1)),
                replace: false,
            }
        ],
        "its key stands for the code, and it is told so, where it stands already"
    );

    let (_, effects) = apply(
        &mut state,
        Msg::Introduced {
            host: host("Air"),
            result: Ok(()),
        },
    );
    assert_eq!(effects, []);
    assert_eq!(state.snapshot().pairing_over_ssh, None);
    assert_eq!(
        toast(&state),
        Some(Toast::PairedOverSsh {
            computer: air(),
            host: host("Air"),
        })
    );
}

#[test]
fn a_key_over_ssh_that_is_not_the_cards_trusts_nothing() {
    let mut state = waiting_for_air();
    let before = desk(&state);
    let _ = apply(
        &mut state,
        Msg::PairOverSsh {
            computer: air().id,
            replace: false,
        },
    );

    let (_, effects) = apply(
        &mut state,
        Msg::RemoteKeyHeard {
            host: host("Air"),
            key: Ok(key_of(&mini(), MINI)),
        },
    );

    assert_eq!(
        effects,
        [],
        "the other Burrow is not asked to trust this one"
    );
    assert_eq!(desk(&state), before, "mini is not trusted");
    assert_eq!(
        toast(&state),
        Some(Toast::Refused(Refusal::NotTheCard {
            host: host("Air"),
            card: air().name,
        }))
    );
    assert_eq!(state.snapshot().pairing_over_ssh, None);
}

#[test]
fn ssh_that_fails_says_why_and_trusts_nothing() {
    let mut state = waiting_for_air();
    let _ = apply(
        &mut state,
        Msg::PairOverSsh {
            computer: air().id,
            replace: false,
        },
    );
    let error = remote::Error::SignIn("Host key verification failed.".into());

    let (_, effects) = apply(
        &mut state,
        Msg::RemoteKeyHeard {
            host: host("Air"),
            key: Err(error.clone()),
        },
    );

    assert_eq!(effects, []);
    assert_eq!(
        toast(&state),
        Some(Toast::Refused(Refusal::Remote {
            host: host("Air"),
            error,
            trusted_here: None,
        }))
    );
}

#[test]
fn the_other_burrow_saying_no_leaves_it_trusted_here_and_says_so() {
    let mut state = waiting_for_air();
    let _ = apply(
        &mut state,
        Msg::PairOverSsh {
            computer: air().id,
            replace: false,
        },
    );
    let _ = apply(
        &mut state,
        Msg::RemoteKeyHeard {
            host: host("Air"),
            key: Ok(key_of(&air(), AIR)),
        },
    );
    let error = remote::Error::NotRunning;

    let _ = apply(
        &mut state,
        Msg::Introduced {
            host: host("Air"),
            result: Err(error.clone()),
        },
    );

    assert_eq!(
        toast(&state),
        Some(Toast::Refused(Refusal::Remote {
            host: host("Air"),
            error,
            trusted_here: Some(air()),
        }))
    );
    assert!(
        matches!(status_of(&state, &air()), Some(ComputerStatus::Waiting(_))),
        "the code still pairs them"
    );
}

#[test]
fn one_pairing_over_ssh_at_a_time_and_none_without_a_host() {
    let mut state = waiting_for_air();
    let _ = apply(
        &mut state,
        Msg::PairOverSsh {
            computer: air().id,
            replace: false,
        },
    );

    let (_, effects) = apply(
        &mut state,
        command(
            1,
            Command::PairOverSsh {
                host: host("mini"),
                replace: false,
            },
        ),
    );
    assert_eq!(
        effects,
        [answer(
            1,
            Answer::Refused(Refusal::Busy { host: host("Air") })
        )]
    );

    let mut no_hosts = with(
        vec![
            studio_placed(),
            placed(mini(), cell(3, 1), Arranger::ThisComputer),
        ],
        &["air"],
    );
    let (_, effects) = apply(
        &mut no_hosts,
        Msg::PairOverSsh {
            computer: mini().id,
            replace: false,
        },
    );
    assert_eq!(effects, []);
    assert_eq!(
        toast(&no_hosts),
        Some(Toast::Refused(Refusal::NoHost { card: mini().name }))
    );
}

#[test]
fn pairing_over_ssh_from_a_terminal_places_the_computer_and_answers_at_the_end() {
    let mut state = started();

    let (_, effects) = apply(
        &mut state,
        command(
            4,
            Command::PairOverSsh {
                host: host("air.lan"),
                replace: false,
            },
        ),
    );
    assert_eq!(effects, [Effect::FetchRemoteKey(host("air.lan"))]);

    let (_, effects) = apply(
        &mut state,
        Msg::RemoteKeyHeard {
            host: host("air.lan"),
            key: Ok(key_of(&air(), AIR)),
        },
    );
    assert_eq!(
        effects,
        [
            Effect::KeepDesk(vec![
                studio_placed(),
                placed(air(), cell(3, 1), Arranger::ThisComputer)
            ]),
            Effect::Introduce {
                host: host("air.lan"),
                key: key_of(&studio(), STUDIO),
                at: Some(cell(3, 1)),
                replace: false,
            },
        ]
    );

    let (_, effects) = apply(
        &mut state,
        Msg::Introduced {
            host: host("air.lan"),
            result: Ok(()),
        },
    );
    assert_eq!(
        effects,
        [answer(
            4,
            Answer::PairedOverSsh {
                computer: air(),
                host: host("air.lan"),
            }
        )]
    );
    assert_eq!(toast(&state), None, "the terminal is told, not the window");
}

#[test]
fn ssh_reaching_this_very_computer_trusts_nothing() {
    let mut state = started();
    let _ = apply(
        &mut state,
        command(
            1,
            Command::PairOverSsh {
                host: host("localhost"),
                replace: false,
            },
        ),
    );

    let (_, effects) = apply(
        &mut state,
        Msg::RemoteKeyHeard {
            host: host("localhost"),
            key: Ok(key_of(&studio(), STUDIO)),
        },
    );

    assert_eq!(
        effects,
        [answer(
            1,
            Answer::Refused(Refusal::ReachedItself {
                host: host("localhost"),
            })
        )]
    );
    assert_eq!(desk(&state), [studio_placed()]);
}

#[test]
fn an_answer_from_ssh_that_nothing_waits_for_is_left_out() {
    let mut state = started();

    let (changed, effects) = apply(
        &mut state,
        Msg::RemoteKeyHeard {
            host: host("air"),
            key: Ok(key_of(&air(), AIR)),
        },
    );

    assert_eq!(changed, Changed::No);
    assert_eq!(effects, []);
    assert_eq!(desk(&state), [studio_placed()]);
}
