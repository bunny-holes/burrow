//! The rules of places, as the draft's tests have them (`design/src/lib/desk.spec.ts`), with its sample: an office and a
//! home, and thinkpad, a laptop that stands on both desks.

use proptest::prelude::*;

use super::*;
use crate::computer::{ComputerName, Os};
use crate::port_number::PortNumber;
use crate::tailscale::TailscaleAddresses;

const OFFICE: NetworkId = NetworkId::from_hash([1; 16]);
const HOME: NetworkId = NetworkId::from_hash([2; 16]);
const GUEST: NetworkId = NetworkId::from_hash([3; 16]);

fn id(key: &str) -> ComputerId {
    ComputerId::from_claim(key).expect("a test id is valid")
}

fn computer(key: &str) -> Computer {
    Computer {
        id: id(key),
        name: ComputerName::from_claim(key).expect("a test name is valid"),
        os: Os::Windows,
    }
}

fn cell(column: u8, row: u8) -> Cell {
    Cell::new(column, row).expect("a test cell is on the board")
}

fn on_desk(key: &str, column: u8, row: u8) -> Placed {
    Placed {
        computer: computer(key),
        cell: cell(column, row),
        arranger: Arranger::ThisComputer,
    }
}

/// The way to a computer at `100.64.0.<last>`.
fn way(last: u8) -> TailscaleWay {
    TailscaleWay {
        addresses: TailscaleAddresses::from_claim([[100, 64, 0, last].into()])
            .expect("one of Tailscale's"),
        port: PortNumber::new(24800).expect("not 0"),
    }
}

fn name(typed: &str) -> PlaceName {
    PlaceName::from_typed(typed).expect("a test name has letters")
}

fn kept(called: &str, mark: Mark, network: NetworkId, computers: Vec<Placed>) -> KeptPlace {
    KeptPlace {
        name: name(called),
        mark,
        networks: vec![network],
        computers,
    }
}

/// The sample as it is kept.
fn sample() -> KeptPlaces {
    KeptPlaces {
        places: vec![
            kept(
                "Office",
                Mark::Steps,
                OFFICE,
                vec![on_desk("desk", 3, 1), on_desk("thinkpad", 1, 1)],
            ),
            kept(
                "Home",
                Mark::Ears,
                HOME,
                vec![
                    on_desk("surface", 1, 1),
                    on_desk("kiosk", 2, 0),
                    on_desk("thinkpad", 0, 1),
                ],
            ),
        ],
        ..KeptPlaces::default()
    }
}

/// The sample with this computer, studio, on `network`.
fn at(network: NetworkId) -> Places {
    let mut places = Places::restore(computer("studio"), sample());
    places.arrive(Some(network));
    places
}

/// Nobody waits for a code in most of these tests.
fn everyone(_: &ComputerId) -> bool {
    true
}

fn cells(places: &Places) -> Vec<(&str, Cell)> {
    places
        .desk()
        .placed()
        .iter()
        .map(|placed| (placed.computer.id.as_str(), placed.cell))
        .collect()
}

fn here(places: &Places) -> Option<&str> {
    places.here().map(|place| place.name().as_str())
}

fn place_id(places: &Places, called: &str) -> PlaceId {
    places
        .named(&name(called))
        .expect("the test names a place there is")
        .id()
}

/// Who is listed elsewhere, and under which place.
fn elsewhere(places: &Places) -> Vec<(&str, Option<&str>)> {
    places
        .elsewhere()
        .into_iter()
        .map(|(computer, place)| {
            let place = place.and_then(|id| places.find(id));
            (
                computer.id.as_str(),
                place.map(|place| place.name().as_str()),
            )
        })
        .collect()
}

#[test]
fn the_network_opens_the_desk_of_its_place_with_this_computer_in_the_middle() {
    let office = at(OFFICE);
    assert_eq!(here(&office), Some("Office"));
    assert_eq!(
        cells(&office),
        [
            ("studio", Cell::MIDDLE),
            ("desk", cell(3, 1)),
            ("thinkpad", cell(1, 1)),
        ]
    );

    let home = at(HOME);
    assert_eq!(here(&home), Some("Home"));
    assert_eq!(
        cells(&home),
        [
            ("studio", Cell::MIDDLE),
            ("surface", cell(1, 1)),
            ("kiosk", cell(2, 0)),
            ("thinkpad", cell(0, 1)),
        ],
        "the laptop stands on both, in a cell of its own on each"
    );
}

#[test]
fn an_arrangement_is_kept_while_this_computer_is_away() {
    let mut places = at(OFFICE);
    assert!(places.move_to(&id("desk"), cell(2, 2)));

    places.leave();
    places.arrive(Some(HOME));
    assert_eq!(places.desk().at(cell(2, 2)), None);
    places.arrive(Some(OFFICE));

    assert_eq!(
        places.desk().find(&id("desk")).map(|placed| placed.cell),
        Some(cell(2, 2))
    );
}

#[test]
fn between_two_networks_the_desk_stays_in_sight_and_this_computer_is_at_no_place() {
    let mut places = at(OFFICE);
    let office = place_id(&places, "Office");

    places.leave();

    assert_eq!(
        places.whereabouts(),
        Whereabouts::Between { last: Some(office) }
    );
    assert_eq!(places.whereabouts().network(), None);
    assert_eq!(here(&places), Some("Office"));
    assert!(places.desk().holds(&id("desk")));
    places.leave();
    assert_eq!(here(&places), Some("Office"), "left once, not twice");
}

#[test]
fn a_paired_computer_is_listed_once_on_the_desk_or_elsewhere() {
    assert_eq!(
        elsewhere(&at(OFFICE)),
        [("surface", Some("Home")), ("kiosk", Some("Home"))]
    );
    assert_eq!(elsewhere(&at(HOME)), [("desk", Some("Office"))]);
    assert_eq!(
        elsewhere(&at(GUEST)),
        [
            ("desk", Some("Office")),
            ("thinkpad", Some("Office")),
            ("surface", Some("Home")),
            ("kiosk", Some("Home")),
        ],
        "a laptop of two desks is listed under the first"
    );
}

#[test]
fn outside_this_computer_is_alone_and_nobody_is_put_beside_it() {
    for network in [Some(GUEST), None] {
        let mut places = at(OFFICE);
        places.arrive(network);

        assert_eq!(places.whereabouts(), Whereabouts::Outside { network });
        assert_eq!(cells(&places), [("studio", Cell::MIDDLE)]);
        assert!(!places.place(computer("air"), cell(3, 1)));
        assert_eq!(places.place_beside(computer("air")), None);
        assert_eq!(places.follow(computer("air"), cell(3, 1)), None);
        assert_eq!(cells(&places), [("studio", Cell::MIDDLE)]);
        assert!(!places.knows(&id("air")));
    }
}

#[test]
fn a_place_is_made_outside_with_a_name_and_a_mark_of_its_own_and_starts_with_this_computer_alone() {
    assert!(!at(OFFICE).make(OFFICE, name("Studio"), Mark::Kite));

    let mut places = at(GUEST);
    assert!(!places.make(GUEST, name("office"), Mark::Kite), "its name");
    assert!(
        !places.make(GUEST, name("Studio"), Mark::Steps),
        "its mark is the office's"
    );
    assert_eq!(places.suggested_mark(), Mark::Peak);
    assert!(places.make(GUEST, name("Studio"), Mark::Peak));

    assert_eq!(here(&places), Some("Studio"));
    assert_eq!(cells(&places), [("studio", Cell::MIDDLE)]);
    assert_eq!(places.elsewhere().len(), 4);
    places.arrive(Some(OFFICE));
    places.arrive(Some(GUEST));
    assert_eq!(here(&places), Some("Studio"));
}

#[test]
fn an_answer_about_a_network_left_since_changes_nothing() {
    let mut places = at(GUEST);
    let home = place_id(&places, "Home");
    let another = NetworkId::from_hash([4; 16]);

    places.leave();
    assert!(!places.join(GUEST, home), "not known yet");
    assert!(!places.make(GUEST, name("Studio"), Mark::Kite));
    places.arrive(Some(another));
    assert!(!places.join(GUEST, home), "on another one");
    assert!(!places.make(GUEST, name("Studio"), Mark::Kite));
    places.arrive(None);
    assert!(!places.join(GUEST, home), "on none");

    places.arrive(Some(OFFICE));
    assert!(!places.forget_network(HOME), "not the one it is on");
    assert_eq!(here(&places), Some("Office"));
    assert_eq!(places.iter().count(), 2);
    assert!(places.iter().all(|place| place.networks().len() == 1));
}

#[test]
fn a_place_takes_one_more_network_and_opens_its_desk_there() {
    let office = place_id(&at(OFFICE), "Office");
    assert!(!at(OFFICE).join(OFFICE, office), "it is there already");

    let mut places = at(GUEST);
    assert!(
        !places.join(GUEST, PlaceId::new(99)),
        "there is no such place"
    );
    let home = place_id(&places, "Home");
    assert!(places.join(GUEST, home));

    assert_eq!(here(&places), Some("Home"));
    assert_eq!(cells(&places), cells(&at(HOME)));
    let home = places.here().expect("at home");
    assert_eq!(home.networks(), [HOME, GUEST]);
}

#[test]
fn both_networks_open_one_desk_and_forgetting_one_keeps_the_other() {
    let mut places = at(GUEST);
    let (home, office) = (place_id(&places, "Home"), place_id(&places, "Office"));
    assert!(places.join(GUEST, home));
    assert!(places.move_to(&id("surface"), cell(2, 2)));
    places.arrive(Some(HOME));
    assert!(places.desk().at(cell(2, 2)).is_some(), "one desk for both");

    assert!(places.forget_network(HOME));

    assert_eq!(
        places.whereabouts(),
        Whereabouts::Outside {
            network: Some(HOME)
        }
    );
    places.arrive(Some(GUEST));
    assert_eq!(here(&places), Some("Home"));
    places.arrive(Some(HOME));
    assert_eq!(here(&places), None);
    assert!(places.join(HOME, office), "it was the office's all along");
    assert_eq!(here(&places), Some("Office"));
}

#[test]
fn a_forgotten_place_keeps_its_pairings_without_a_desk() {
    let mut places = at(OFFICE);
    let home = place_id(&places, "Home");
    assert!(!places.forget(PlaceId::new(99), everyone));

    assert!(places.forget(home, everyone));

    assert_eq!(here(&places), Some("Office"));
    assert_eq!(elsewhere(&places), [("surface", None), ("kiosk", None)]);
    assert!(places.knows(&id("surface")));
    assert_eq!(places.places_of(&id("surface")).count(), 0);
    assert!(places.desk().holds(&id("thinkpad")), "it has another desk");
    assert!(!places.forget(home, everyone), "forgotten once");
    places.arrive(Some(HOME));
    assert_eq!(here(&places), None, "its networks are not known any more");
}

#[test]
fn forgetting_the_place_this_computer_is_at_puts_it_outside_even_when_it_was_the_last() {
    let mut places = at(OFFICE);
    let (office, home) = (place_id(&places, "Office"), place_id(&places, "Home"));

    assert!(places.forget(office, everyone));
    assert_eq!(
        places.whereabouts(),
        Whereabouts::Outside {
            network: Some(OFFICE)
        }
    );
    assert_eq!(
        elsewhere(&places),
        [
            ("surface", Some("Home")),
            ("kiosk", Some("Home")),
            ("thinkpad", Some("Home")),
            ("desk", None),
        ]
    );

    assert!(places.forget(home, everyone));
    assert_eq!(places.iter().count(), 0);
    assert_eq!(places.elsewhere().len(), 4);
    assert_eq!(places.suggested_mark(), Mark::Steps, "every mark is free");
    assert!(places.make(OFFICE, name("Studio"), Mark::Steps));
    assert_eq!(here(&places), Some("Studio"));
    assert_ne!(
        place_id(&places, "Studio"),
        office,
        "a late click about the office is not about this one"
    );
}

#[test]
fn a_place_is_not_forgotten_while_the_network_may_be_its_own() {
    let mut places = at(OFFICE);
    let office = place_id(&places, "Office");
    places.leave();

    assert!(!places.forget(office, everyone));
    assert_eq!(places.iter().count(), 2);
}

/// A computer that was only put on the desk is trusted by nobody yet, so nothing may keep it as if it were.
#[test]
fn a_computer_that_waits_for_its_code_is_not_kept_when_its_place_is_forgotten() {
    let mut places = at(OFFICE);
    let office = place_id(&places, "Office");
    assert!(places.place(computer("air"), cell(4, 1)));
    let trusted = |computer: &ComputerId| *computer != id("air");

    let kept = places.keep(trusted);
    assert!(
        kept.places
            .iter()
            .all(|place| place.computers.iter().all(|c| c.computer.id != id("air")))
    );
    assert!(places.forget(office, trusted));

    assert!(!places.knows(&id("air")));
    assert!(places.knows(&id("desk")));
}

#[test]
fn a_place_is_renamed_but_not_to_another_ones_name_or_mark() {
    let mut places = at(OFFICE);
    let home = place_id(&places, "Home");

    assert!(!places.rename(home, name("Office"), Mark::Ears));
    assert!(!places.rename(home, name("Flat"), Mark::Steps));
    assert_eq!(elsewhere(&places)[0], ("surface", Some("Home")));
    assert!(places.rename(home, name("home"), Mark::Ears), "its own");
    assert!(places.rename(home, name("Flat"), Mark::Clover));

    assert_eq!(elsewhere(&places)[0], ("surface", Some("Flat")));
    let flat = places.find(home).expect("it is the same place");
    assert_eq!((flat.mark(), flat.networks()), (Mark::Clover, &[HOME][..]));
}

#[test]
fn every_place_has_a_mark_of_its_own_however_many_there_are() {
    let mut places = at(GUEST);
    for number in 4..20 {
        places.arrive(Some(NetworkId::from_hash([number; 16])));
        let mark = places.suggested_mark();
        let network = NetworkId::from_hash([number; 16]);
        assert!(places.make(network, name(&format!("Desk {number}")), mark));
    }

    let mut marks: Vec<String> = places
        .iter()
        .map(|place| place.mark().to_string())
        .collect();
    marks.sort();
    marks.dedup();
    assert_eq!(marks.len(), 18);
}

#[test]
fn a_known_computer_put_on_another_desk_stands_on_both() {
    let mut places = at(OFFICE);

    assert!(places.place(computer("surface"), cell(4, 1)));

    let on: Vec<&str> = places
        .places_of(&id("surface"))
        .map(|place| place.name().as_str())
        .collect();
    assert_eq!(on, ["Office", "Home"]);
    assert_eq!(elsewhere(&places), [("kiosk", Some("Home"))]);
    assert!(places.take_off(&id("surface")), "off this desk alone");
    assert!(places.knows(&id("surface")));
    assert!(!places.take_off(&id("surface")), "it is not here any more");
}

#[test]
fn a_computer_without_a_desk_is_listed_so_until_it_stands_on_one() {
    let mut places = at(OFFICE);
    let home = place_id(&places, "Home");
    places.forget(home, everyone);

    assert!(places.follow(computer("surface"), cell(4, 1)).is_some());
    assert!(places.place_beside(computer("kiosk")).is_some());

    assert_eq!(elsewhere(&places), []);
    assert_eq!(places.keep(everyone).unplaced, [], "both have a desk");
    assert!(places.take_off(&id("surface")));
    assert_eq!(
        elsewhere(&places),
        [("surface", None)],
        "it was paired before it stood here"
    );
    assert!(places.forget_computer(&id("surface")));
    assert!(!places.knows(&id("surface")), "until the pairing ends");
}

#[test]
fn a_computer_known_from_one_desk_alone_is_not_known_off_it() {
    let mut places = at(OFFICE);

    assert!(places.take_off(&id("desk")));

    assert!(!places.knows(&id("desk")));
    assert!(
        places.take_off(&id("thinkpad")) && places.knows(&id("thinkpad")),
        "the laptop has a desk at home too"
    );
}

#[test]
fn ending_a_pairing_takes_the_computer_off_every_desk() {
    let mut places = at(OFFICE);

    assert!(places.forget_computer(&id("thinkpad")));
    assert!(places.forget_computer(&id("surface")), "one elsewhere too");
    assert!(!places.forget_computer(&id("thinkpad")), "ended once");
    assert!(
        !places.forget_computer(&id("studio")),
        "this computer stays"
    );

    assert_eq!(places.places_of(&id("thinkpad")).count(), 0);
    places.arrive(Some(HOME));
    assert_eq!(
        cells(&places),
        [("studio", Cell::MIDDLE), ("kiosk", cell(2, 0))]
    );
}

#[test]
fn where_a_computer_answers_is_remembered_as_long_as_it_is_known() {
    let mut places = at(OFFICE);

    assert!(places.learn_way(&id("desk"), way(1)));
    assert!(places.learn_way(&id("surface"), way(2)), "one elsewhere");
    assert!(
        !places.learn_way(&id("desk"), way(1)),
        "the same again is no news"
    );
    assert!(places.learn_way(&id("desk"), way(3)));
    assert!(!places.learn_way(&id("stranger"), way(4)));

    assert_eq!(
        places.way_to(&id("desk")),
        Some(way(3)),
        "what it told last"
    );
    assert_eq!(places.way_to(&id("stranger")), None);
    places.take_off(&id("desk"));
    assert_eq!(places.way_to(&id("desk")), None, "it stood nowhere else");
    places.forget_computer(&id("surface"));
    assert_eq!(places.ways().count(), 0);
}

/// Two accounts of one computer share its addresses, and whichever runs Burrow alone takes the first port.
#[test]
fn of_two_that_answer_at_the_same_address_the_later_to_say_so_is_right() {
    let mut places = at(OFFICE);
    places.learn_way(&id("desk"), way(1));

    assert!(places.learn_way(&id("surface"), way(1)));

    assert_eq!(places.way_to(&id("desk")), None);
    assert_eq!(places.way_to(&id("surface")), Some(way(1)));
}

#[test]
fn a_way_to_a_computer_not_trusted_is_not_kept() {
    let mut places = at(OFFICE);
    places.learn_way(&id("desk"), way(1));
    places.learn_way(&id("thinkpad"), way(2));

    let kept = places.keep(|computer| computer != &id("desk"));

    let ways: Vec<_> = kept.ways.iter().map(|kept| &kept.computer).collect();
    assert_eq!(ways, [&id("thinkpad")]);
    let mut wrong = kept.clone();
    wrong.ways.push(KeptWay {
        computer: id("stranger"),
        way: way(9),
    });
    let again = Places::restore(computer("studio"), wrong);
    assert_eq!(again.keep(everyone).ways, kept.ways);
}

#[test]
fn the_places_come_back_as_they_were_kept() {
    let mut places = at(GUEST);
    let home = place_id(&places, "Home");
    let office = place_id(&places, "Office");
    places.join(GUEST, home);
    places.learn_way(&id("desk"), way(1));
    places.forget(office, everyone);

    let kept = places.keep(everyone);

    assert_eq!(
        kept.unplaced,
        [computer("desk")],
        "thinkpad is at home as well"
    );
    assert_eq!(kept.ways.len(), 1, "its place is gone, and it is paired");
    assert_eq!(kept.places[0].networks, [HOME, GUEST]);
    assert_eq!(kept.desk_without_a_place, []);
    let again = Places::restore(computer("studio"), kept.clone());
    assert_eq!(again.keep(everyone), kept);
    assert_eq!(again.whereabouts(), Whereabouts::Between { last: None });
}

#[test]
fn what_is_kept_wrong_is_left_out() {
    let mut kept_places = sample();
    let office = kept_places.places[0].clone();
    kept_places.places.push(kept(
        "OFFICE",
        Mark::Moon,
        GUEST,
        vec![on_desk("late", 3, 1)],
    ));
    kept_places.places.push(KeptPlace {
        networks: vec![OFFICE, GUEST, GUEST],
        ..kept("Cabin", office.mark, OFFICE, Vec::new())
    });
    kept_places.unplaced = vec![
        computer("desk"),
        computer("air"),
        computer("air"),
        computer("studio"),
    ];

    let places = Places::restore(computer("studio"), kept_places);

    let seen: Vec<_> = places
        .iter()
        .map(|place| {
            (
                place.name().as_str(),
                place.mark(),
                place.networks().to_vec(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("Office", Mark::Steps, vec![OFFICE]),
            ("Home", Mark::Ears, vec![HOME]),
            ("Cabin", Mark::Peak, vec![GUEST]),
        ],
        "one name once, one network once, and a free mark for one taken"
    );
    assert!(!places.knows(&id("late")));
    assert_eq!(places.keep(everyone).unplaced, [computer("air")]);
}

/// A desk an earlier build kept: it holds this computer too, and knows no place.
fn kept_before_places() -> KeptPlaces {
    KeptPlaces {
        desk_without_a_place: vec![on_desk("studio", 2, 1), on_desk("desk", 3, 1)],
        ..KeptPlaces::default()
    }
}

#[test]
fn a_desk_kept_before_there_were_places_becomes_one_on_the_first_network() {
    let mut places = Places::restore(computer("studio"), kept_before_places());
    assert!(places.knows(&id("desk")), "trusted from the start");

    assert!(!places.arrive(None));
    assert_eq!(here(&places), None, "no network to know again");
    assert_eq!(
        places.keep(everyone).desk_without_a_place,
        [on_desk("desk", 3, 1)],
        "it still waits, at the next start too"
    );
    assert!(places.arrive(Some(GUEST)), "the place is to be kept now");

    let main = places.here().expect("the desk opens");
    assert_eq!((main.name().as_str(), main.mark()), ("Main", Mark::Steps));
    assert_eq!(main.networks(), [GUEST]);
    assert!(places.desk().holds(&id("desk")));
    let kept = places.keep(everyone);
    assert_eq!((kept.places.len(), kept.desk_without_a_place.len()), (1, 0));

    assert!(!places.arrive(Some(HOME)));
    assert_eq!(here(&places), None, "the first network alone is taken");
}

#[test]
fn a_desk_with_nobody_else_on_it_becomes_no_place() {
    let alone = KeptPlaces {
        desk_without_a_place: vec![on_desk("studio", 2, 1)],
        ..KeptPlaces::default()
    };

    let mut places = Places::restore(computer("studio"), alone);
    places.arrive(Some(GUEST));

    assert_eq!(places.iter().count(), 0);
    assert_eq!(
        places.whereabouts(),
        Whereabouts::Outside {
            network: Some(GUEST)
        }
    );
}

/// What may happen to the places, with small numbers for networks, places, computers and names, so that they meet.
#[derive(Clone, Debug)]
enum Happens {
    Leave,
    Arrive(Option<u8>),
    Make(u8, u8, usize),
    Join(u8, u32),
    ForgetNetwork(u8),
    Rename(u32, u8, usize),
    Forget(u32),
    Place(u8, u8, u8),
    Follow(u8, u8, u8),
    TakeOff(u8),
    ForgetComputer(u8),
    LearnWay(u8, u8),
}

fn happens() -> impl Strategy<Value = Happens> {
    prop_oneof![
        Just(Happens::Leave),
        proptest::option::of(0u8..5).prop_map(Happens::Arrive),
        (0u8..5, 0u8..5, 0usize..12).prop_map(|(n, name, mark)| Happens::Make(n, name, mark)),
        (0u8..5, 1u32..8).prop_map(|(network, place)| Happens::Join(network, place)),
        (0u8..5).prop_map(Happens::ForgetNetwork),
        (1u32..8, 0u8..5, 0usize..12).prop_map(|(id, name, mark)| Happens::Rename(id, name, mark)),
        (1u32..8).prop_map(Happens::Forget),
        (0u8..6, 0u8..5, 0u8..3).prop_map(|(key, c, r)| Happens::Place(key, c, r)),
        (0u8..6, 0u8..5, 0u8..3).prop_map(|(key, c, r)| Happens::Follow(key, c, r)),
        (0u8..6).prop_map(Happens::TakeOff),
        (0u8..6).prop_map(Happens::ForgetComputer),
        (0u8..6, 0u8..3).prop_map(|(key, last)| Happens::LearnWay(key, last)),
    ]
}

proptest! {
    #[test]
    fn whatever_happens_the_places_stay_apart_and_only_ending_a_pairing_ends_one(
        steps in proptest::collection::vec(happens(), 0..60)
    ) {
        let network = |n: u8| NetworkId::from_hash([n; 16]);
        let called = |n: u8| name(&format!("place {n}"));
        let key = |n: u8| format!("c{n}");
        // c0 is this computer.
        let mut places = Places::new(computer("c0"));

        for step in steps {
            let known: Vec<ComputerId> = (1..6).map(|n| id(&key(n))).filter(|id| places.knows(id)).collect();
            let mut ended = None;
            match step {
                Happens::Leave => places.leave(),
                Happens::Arrive(n) => {
                    places.arrive(n.map(network));
                }
                Happens::Make(n, name, mark) => {
                    places.make(network(n), called(name), Mark::SHAPES[mark]);
                }
                Happens::Join(n, place) => {
                    places.join(network(n), PlaceId::new(place));
                }
                Happens::ForgetNetwork(n) => {
                    places.forget_network(network(n));
                }
                Happens::Rename(place, name, mark) => {
                    places.rename(PlaceId::new(place), called(name), Mark::SHAPES[mark]);
                }
                Happens::Forget(place) => {
                    places.forget(PlaceId::new(place), everyone);
                }
                Happens::Place(n, column, row) => {
                    places.place(computer(&key(n)), cell(column, row));
                }
                Happens::Follow(n, column, row) => {
                    places.follow(computer(&key(n)), cell(column, row));
                }
                Happens::TakeOff(n) => {
                    places.take_off(&id(&key(n)));
                    ended = Some(id(&key(n)));
                }
                Happens::ForgetComputer(n) => {
                    places.forget_computer(&id(&key(n)));
                    ended = Some(id(&key(n)));
                    prop_assert!(!places.knows(&id(&key(n))));
                }
                Happens::LearnWay(n, last) => {
                    places.learn_way(&id(&key(n)), way(last));
                }
            }

            for computer in known {
                prop_assert!(places.knows(&computer) || Some(&computer) == ended.as_ref());
            }
            let all: Vec<&Place> = places.iter().collect();
            for (at, place) in all.iter().enumerate() {
                prop_assert_eq!(place.desk().find(&id("c0")).map(|placed| placed.cell), Some(Cell::MIDDLE));
                for other in &all[..at] {
                    prop_assert!(!place.name().reads_as(other.name()));
                    prop_assert_ne!(place.mark(), other.mark());
                    prop_assert!(!place.networks().iter().any(|n| other.networks().contains(n)));
                }
            }
            for computer in &places.unplaced {
                prop_assert_eq!(places.unplaced.iter().filter(|other| other.id == computer.id).count(), 1);
            }
            for kept in places.ways() {
                prop_assert!(places.knows(&kept.computer));
                prop_assert_eq!(places.ways().filter(|other| other.computer == kept.computer).count(), 1);
                prop_assert_eq!(places.ways().filter(|other| other.way == kept.way).count(), 1);
            }
            match places.whereabouts() {
                Whereabouts::At { place, network } => {
                    prop_assert!(places.find(place).is_some_and(|place| place.networks().contains(&network)));
                }
                Whereabouts::Outside { network } => {
                    prop_assert!(network.is_none_or(|network| places.place_of(network).is_none()));
                    prop_assert_eq!(places.desk().placed().len(), 1);
                }
                Whereabouts::Between { last } => {
                    prop_assert!(last.is_none_or(|last| places.find(last).is_some()));
                }
            }
            let kept = places.keep(everyone);
            prop_assert_eq!(Places::restore(computer("c0"), kept.clone()).keep(everyone), kept);
        }
    }
}
