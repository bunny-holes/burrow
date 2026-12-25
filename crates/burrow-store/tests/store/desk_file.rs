//! The file that keeps the places and their desks: what it looks like, and what is made of one that is not as written.

use std::fs;
use std::net::IpAddr;

use burrow_app::port::store::{Error, Store};
use burrow_domain::{
    Arranger, Cell, Computer, ComputerId, ComputerName, KeptPlace, KeptPlaces, KeptWay, Mark,
    NetworkId, Os, PlaceName, Placed, PortNumber, TailscaleAddresses, TailscaleWay,
};
use burrow_store::FileStore;
use tempfile::TempDir;

const STUDIO_ID: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";
const AIR_ID: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
const PC_ID: &str = "5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d";
const OFFICE_NETWORK: &str = "00112233445566778899aabbccddeeff";

fn computer(id: &str, name: &str, os: Os) -> Computer {
    Computer {
        id: ComputerId::from_claim(id).expect("a test id is valid"),
        name: ComputerName::from_claim(name).expect("a test name is valid"),
        os,
    }
}

fn placed(id: &str, name: &str, os: Os, column: u8, row: u8) -> Placed {
    Placed {
        computer: computer(id, name, os),
        cell: Cell::new(column, row).expect("a test cell is on the board"),
        arranger: Arranger::ThisComputer,
    }
}

fn way(id: &str, addresses: &[&str], port: u16) -> KeptWay {
    let addresses = addresses
        .iter()
        .map(|address| address.parse::<IpAddr>().expect("a test address is one"));
    KeptWay {
        computer: ComputerId::from_claim(id).expect("a test id is valid"),
        way: TailscaleWay {
            addresses: TailscaleAddresses::from_claim(addresses).expect("Tailscale's"),
            port: PortNumber::new(port).expect("a test port is not 0"),
        },
    }
}

fn place(name: &str, mark: Mark, networks: &[&str], computers: Vec<Placed>) -> KeptPlace {
    KeptPlace {
        name: PlaceName::from_typed(name).expect("a test name is valid"),
        mark,
        networks: networks
            .iter()
            .map(|network| NetworkId::from_hex(network).expect("a test network is hex"))
            .collect(),
        computers,
    }
}

fn keep(folder: &TempDir, places: &KeptPlaces) -> String {
    FileStore::at(folder.path().to_owned())
        .keep_places(places)
        .expect("the folder takes the places");
    fs::read_to_string(folder.path().join("desk.toml")).expect("the file was kept")
}

fn write_by_hand(folder: &TempDir, text: &str) {
    fs::write(folder.path().join("desk.toml"), text).expect("the file is written");
}

fn recall(folder: &TempDir) -> Result<KeptPlaces, Error> {
    FileStore::at(folder.path().to_owned()).places()
}

#[test]
fn the_kept_places_read_like_this() {
    let folder = TempDir::new().expect("a temporary folder is made");
    let air = placed(AIR_ID, "air-13", Os::Mac, 3, 1);
    let places = KeptPlaces {
        places: vec![
            place(
                "Office",
                Mark::Steps,
                &[OFFICE_NETWORK, "ffeeddccbbaa99887766554433221100"],
                vec![
                    air.clone(),
                    Placed {
                        arranger: Arranger::Other,
                        ..placed(PC_ID, "desk-pc", Os::Windows, 1, 1)
                    },
                ],
            ),
            place("Cabin", Mark::Number(13), &[], vec![air]),
        ],
        unplaced: vec![computer(STUDIO_ID, "studio-mac", Os::Mac)],
        desk_without_a_place: Vec::new(),
        ways: vec![
            way(AIR_ID, &["100.64.0.13", "fd7a:115c:a1e0::13"], 24800),
            way(STUDIO_ID, &["100.64.0.27"], 24803),
        ],
    };

    let text = keep(&folder, &places);

    insta::assert_snapshot!(text);
    assert_eq!(recall(&folder).expect("the file is readable"), places);
}

/// As the last build without places wrote it, but for the words above it.
#[test]
fn a_desk_kept_before_there_were_places_is_read_as_one_without() {
    let folder = TempDir::new().expect("a temporary folder is made");
    write_by_hand(
        &folder,
        &format!(
            r#"
[[computer]]
id = "{STUDIO_ID}"
name = "studio-mac"
os = "mac"
column = 2
row = 1

[[computer]]
id = "{AIR_ID}"
name = "air-13"
os = "mac"
column = 1
row = 1
arranged_by = "it"
"#
        ),
    );

    let recalled = recall(&folder).expect("the file is readable");

    let desk = vec![
        placed(STUDIO_ID, "studio-mac", Os::Mac, 2, 1),
        Placed {
            arranger: Arranger::Other,
            ..placed(AIR_ID, "air-13", Os::Mac, 1, 1)
        },
    ];
    assert_eq!(
        recalled,
        KeptPlaces {
            desk_without_a_place: desk,
            ..KeptPlaces::default()
        }
    );
    insta::assert_snapshot!(keep(&folder, &recalled));
}

#[test]
fn what_cannot_be_a_place_a_network_a_computer_or_a_way_is_left_out() {
    let folder = TempDir::new().expect("a temporary folder is made");
    write_by_hand(
        &folder,
        &format!(
            r#"
[[place]]
name = "Office"
mark = "a mark of a newer build"
networks = ["{OFFICE_NETWORK}", "00:11:22:33:44:55"]

[[place.computer]]
id = "{AIR_ID}"
name = "air-13"
os = "mac"
column = 3
row = 1

[[place.computer]]
id = "has a space"
name = "bad-id"
os = "mac"
column = 1
row = 1

[[place.computer]]
id = "{STUDIO_ID}"
name = "off-the-board"
os = "mac"
column = 9
row = 1

[[place]]
name = "  "
mark = "Ears"
networks = ["ffeeddccbbaa99887766554433221100"]

[[place]]
name = "Cabin"

[[unplaced]]
id = "has a space"
name = "bad-id"
os = "mac"

[[unplaced]]
id = "{PC_ID}"
name = "desk-pc"
os = "haiku"

[[tailscale]]
id = "{AIR_ID}"
addresses = ["192.168.0.13", "100.64.0.13", "not an address"]
port = 24801

[[tailscale]]
id = "{PC_ID}"
addresses = ["8.8.8.8"]
port = 24800

[[tailscale]]
id = "{STUDIO_ID}"
addresses = ["100.64.0.27"]
"#
        ),
    );

    let recalled = recall(&folder).expect("the file is readable");

    assert_eq!(
        recalled,
        KeptPlaces {
            places: vec![
                place(
                    "Office",
                    Mark::Steps,
                    &[OFFICE_NETWORK],
                    vec![placed(AIR_ID, "air-13", Os::Mac, 3, 1)]
                ),
                place("Cabin", Mark::Steps, &[], Vec::new()),
            ],
            // A system this version does not know is another one.
            unplaced: vec![computer(PC_ID, "desk-pc", Os::Other)],
            desk_without_a_place: Vec::new(),
            // An address that is not Tailscale's is none, and a way without a port leads nowhere.
            ways: vec![way(AIR_ID, &["100.64.0.13"], 24801)],
        }
    );
}

#[test]
fn a_file_that_is_not_toml_cannot_be_recalled() {
    let folder = TempDir::new().expect("a temporary folder is made");
    write_by_hand(&folder, "this is [not toml");

    let recalled = recall(&folder);

    assert!(matches!(recalled, Err(Error::Failed(_))), "{recalled:?}");
}
