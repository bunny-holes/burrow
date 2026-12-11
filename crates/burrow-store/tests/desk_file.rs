//! The file that keeps the desk: what it looks like, and what is made of one that is not as written.

use std::fs;

use burrow_app::port::store::{Error, Store};
use burrow_domain::{Arranger, Cell, Computer, ComputerId, ComputerName, Os, Placed};
use burrow_store::FileStore;
use tempfile::TempDir;

const STUDIO_ID: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";
const AIR_ID: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

fn placed(id: &str, name: &str, os: Os, column: u8, row: u8) -> Placed {
    Placed {
        computer: Computer {
            id: ComputerId::from_claim(id).expect("a test id is valid"),
            name: ComputerName::from_claim(name).expect("a test name is valid"),
            os,
        },
        cell: Cell::new(column, row).expect("a test cell is on the board"),
        arranger: Arranger::ThisComputer,
    }
}

fn write_by_hand(folder: &TempDir, text: &str) {
    fs::write(folder.path().join("desk.toml"), text).expect("the file is written");
}

fn recall(folder: &TempDir) -> Result<Vec<Placed>, Error> {
    FileStore::at(folder.path().to_owned()).desk()
}

#[test]
fn the_kept_desk_reads_like_this() {
    let folder = TempDir::new().expect("a temporary folder is made");
    let desk = [
        placed(STUDIO_ID, "studio-mac", Os::Mac, 2, 1),
        placed(AIR_ID, "air-13", Os::Mac, 3, 1),
    ];
    FileStore::at(folder.path().to_owned())
        .keep_desk(&desk)
        .expect("the folder takes a desk");

    let text = fs::read_to_string(folder.path().join("desk.toml")).expect("the file was kept");

    insta::assert_snapshot!(text);
}

#[test]
fn a_kept_desk_with_a_broken_computer_keeps_the_rest() {
    let folder = TempDir::new().expect("a temporary folder is made");
    write_by_hand(
        &folder,
        &format!(
            r#"
[[computer]]
id = "{AIR_ID}"
name = "air-13"
os = "mac"
column = 3
row = 1

[[computer]]
id = "has a space"
name = "bad-id"
os = "mac"
column = 1
row = 1

[[computer]]
id = "{STUDIO_ID}"
name = "off-the-board"
os = "mac"
column = 9
row = 1
"#
        ),
    );

    let recalled = recall(&folder).expect("the file is readable");

    assert_eq!(recalled, [placed(AIR_ID, "air-13", Os::Mac, 3, 1)]);
}

#[test]
fn a_computer_that_arranges_itself_is_kept_so() {
    let folder = TempDir::new().expect("a temporary folder is made");
    let desk = [
        placed(STUDIO_ID, "studio-mac", Os::Mac, 2, 1),
        Placed {
            arranger: Arranger::Other,
            ..placed(AIR_ID, "air-13", Os::Mac, 1, 1)
        },
    ];
    let mut store = FileStore::at(folder.path().to_owned());
    store.keep_desk(&desk).expect("the folder takes a desk");

    let text = fs::read_to_string(folder.path().join("desk.toml")).expect("the file was kept");

    insta::assert_snapshot!(text);
    assert_eq!(recall(&folder).expect("the file is readable"), desk);
}

#[test]
fn a_desk_file_that_is_not_toml_cannot_be_recalled() {
    let folder = TempDir::new().expect("a temporary folder is made");
    write_by_hand(&folder, "this is [not toml");

    let recalled = recall(&folder);

    assert!(matches!(recalled, Err(Error::Failed(_))), "{recalled:?}");
}

#[test]
fn an_os_this_version_does_not_know_is_read_as_other() {
    let folder = TempDir::new().expect("a temporary folder is made");
    write_by_hand(
        &folder,
        &format!(
            r#"
[[computer]]
id = "{AIR_ID}"
name = "air-13"
os = "haiku"
column = 3
row = 1
"#
        ),
    );

    let recalled = recall(&folder).expect("the file is readable");

    assert_eq!(recalled, [placed(AIR_ID, "air-13", Os::Other, 3, 1)]);
}
