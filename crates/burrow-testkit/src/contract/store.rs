//! The Store contract. What one start keeps, the next start finds; keeping again replaces what was kept.
//!
//! Each check takes `open`, which opens the store on the same data folder. Calling it again is the next start.

use std::net::IpAddr;

use burrow_app::port::store::{IdentityKey, Store};
use burrow_domain::{
    Arranger, Cell, Computer, ComputerId, ComputerName, KeptPlace, KeptPlaces, KeptWay, Mark,
    NetworkId, Os, PlaceName, Placed, PortNumber, TailscaleAddresses, TailscaleWay,
};

pub fn a_new_store_holds_no_identity_key(open: impl Fn() -> Box<dyn Store>) {
    let mut store = open();
    assert_eq!(
        store.identity_key().expect("an empty folder is readable"),
        None
    );
}

pub fn a_kept_identity_key_is_there_on_the_next_start(open: impl Fn() -> Box<dyn Store>) {
    let key = IdentityKey::new(vec![7; 138]);
    open()
        .keep_identity_key(&key)
        .expect("the data folder takes a key");

    let kept = open().identity_key().expect("a kept key is readable");

    assert_eq!(kept, Some(key));
}

pub fn keeping_another_identity_key_replaces_the_first(open: impl Fn() -> Box<dyn Store>) {
    let (first, second) = (
        IdentityKey::new(vec![1; 138]),
        IdentityKey::new(vec![2; 64]),
    );
    let mut store = open();
    store
        .keep_identity_key(&first)
        .expect("the data folder takes a key");
    store
        .keep_identity_key(&second)
        .expect("the data folder takes another key");

    let kept = open().identity_key().expect("a kept key is readable");

    assert_eq!(kept, Some(second));
}

pub fn a_new_store_holds_no_places(open: impl Fn() -> Box<dyn Store>) {
    let mut store = open();
    assert_eq!(
        store.places().expect("an empty folder is readable"),
        KeptPlaces::default()
    );
}

fn computer(id: &str, name: &str, os: Os) -> Computer {
    Computer {
        id: ComputerId::from_claim(id).expect("a test id is letters, digits and dashes"),
        name: ComputerName::from_claim(name).expect("a test name has letters"),
        os,
    }
}

fn placed(computer: Computer, column: u8, row: u8, arranger: Arranger) -> Placed {
    Placed {
        computer,
        cell: Cell::new(column, row).expect("a test cell is on the board"),
        arranger,
    }
}

fn place(name: &str, mark: Mark, networks: &[u8], computers: Vec<Placed>) -> KeptPlace {
    KeptPlace {
        name: PlaceName::from_typed(name).expect("a test name has letters"),
        mark,
        networks: networks
            .iter()
            .map(|&network| NetworkId::from_hash([network; NetworkId::LENGTH]))
            .collect(),
        computers,
    }
}

/// Every Os, both arrangers, names a file format could trip on, cells at the edges of the board, a place with several
/// networks and one with nothing, and a computer on two desks.
fn two_places() -> KeptPlaces {
    let laptop = computer("3d4e5f", "air 13", Os::Windows);
    KeptPlaces {
        places: vec![
            place(
                "Home",
                Mark::Ears,
                &[1, 2],
                vec![
                    placed(laptop.clone(), 0, 0, Arranger::ThisComputer),
                    placed(
                        computer("6a7b8c", "책상 위 컴퓨터", Os::Linux),
                        4,
                        2,
                        Arranger::Other,
                    ),
                ],
            ),
            place(
                "the \"big\" room",
                Mark::Number(13),
                &[3],
                vec![placed(laptop, 4, 0, Arranger::Other)],
            ),
            place("별채", Mark::Moon, &[], Vec::new()),
        ],
        unplaced: vec![computer("9d0e1f", "the \"old\" one", Os::Other)],
        desk_without_a_place: Vec::new(),
        ways: vec![
            way("3d4e5f", &[[100, 64, 0, 7].into()], 24800),
            way(
                "9d0e1f",
                &[
                    [100, 127, 255, 1].into(),
                    [0xfd7a, 0x115c, 0xa1e0, 0, 0, 0, 0, 9].into(),
                ],
                65535,
            ),
        ],
    }
}

fn way(id: &str, addresses: &[IpAddr], port: u16) -> KeptWay {
    KeptWay {
        computer: ComputerId::from_claim(id).expect("a test id is letters, digits and dashes"),
        way: TailscaleWay {
            addresses: TailscaleAddresses::from_claim(addresses.iter().copied())
                .expect("one of Tailscale's"),
            port: PortNumber::new(port).expect("a test port is not 0"),
        },
    }
}

pub fn kept_places_are_there_on_the_next_start(open: impl Fn() -> Box<dyn Store>) {
    let places = two_places();
    open()
        .keep_places(&places)
        .expect("the data folder takes the places");

    let recalled = open().places().expect("kept places are readable");

    assert_eq!(recalled, places);
}

/// The desk of a build before places, which the app keeps so until it knows a network.
pub fn a_desk_without_a_place_is_there_on_the_next_start(open: impl Fn() -> Box<dyn Store>) {
    let places = KeptPlaces {
        desk_without_a_place: vec![
            placed(
                computer("0a1b2c", "studio-mac", Os::Mac),
                2,
                1,
                Arranger::ThisComputer,
            ),
            placed(
                computer("3d4e5f", "air 13", Os::Windows),
                3,
                1,
                Arranger::Other,
            ),
        ],
        ..KeptPlaces::default()
    };
    open()
        .keep_places(&places)
        .expect("the data folder takes the places");

    let recalled = open().places().expect("kept places are readable");

    assert_eq!(recalled, places);
}

pub fn keeping_the_places_again_replaces_them(open: impl Fn() -> Box<dyn Store>) {
    let first = two_places();
    let second = KeptPlaces {
        places: vec![place("Home", Mark::Kite, &[2], Vec::new())],
        ..KeptPlaces::default()
    };
    let mut store = open();
    store
        .keep_places(&first)
        .expect("the data folder takes the places");
    store
        .keep_places(&second)
        .expect("the data folder takes other places");

    let recalled = open().places().expect("kept places are readable");

    assert_eq!(recalled, second);
}

pub fn the_places_and_the_identity_key_are_kept_apart(open: impl Fn() -> Box<dyn Store>) {
    let key = IdentityKey::new(vec![7; 138]);
    let places = two_places();
    open()
        .keep_identity_key(&key)
        .expect("the data folder takes a key");
    assert_eq!(
        open().places().expect("no places are readable"),
        KeptPlaces::default()
    );

    open()
        .keep_places(&places)
        .expect("the data folder takes the places");

    let mut store = open();
    assert_eq!(
        store.identity_key().expect("a kept key is readable"),
        Some(key)
    );
    assert_eq!(store.places().expect("kept places are readable"), places);
}

pub fn automatic_updates_keep_the_opt_out(open: impl Fn() -> Box<dyn Store>) {
    assert_eq!(open().automatic_updates(), Ok(None));
    for enabled in [false, true] {
        assert_eq!(open().keep_automatic_updates(enabled), Ok(()));
        assert_eq!(open().automatic_updates(), Ok(Some(enabled)));
    }
}
