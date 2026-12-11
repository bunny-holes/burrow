//! The Store contract. What one start keeps, the next start finds; keeping again replaces what was kept.
//!
//! Each check takes `open`, which opens the store on the same data folder. Calling it again is the next start.

use burrow_app::port::store::{IdentityKey, Store};
use burrow_domain::{Arranger, Cell, Computer, ComputerId, ComputerName, Os, Placed};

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

pub fn a_new_store_holds_no_desk(open: impl Fn() -> Box<dyn Store>) {
    let mut store = open();
    assert_eq!(store.desk().expect("an empty folder is readable"), []);
}

fn kept(id: &str, name: &str, os: Os, column: u8, row: u8) -> Placed {
    Placed {
        computer: Computer {
            id: ComputerId::from_claim(id).expect("a test id is letters, digits and dashes"),
            name: ComputerName::from_claim(name).expect("a test name has letters"),
            os,
        },
        cell: Cell::new(column, row).expect("a test cell is on the board"),
        arranger: Arranger::ThisComputer,
    }
}

pub fn a_kept_desk_is_there_on_the_next_start(open: impl Fn() -> Box<dyn Store>) {
    // Every Os, names a file format could trip on, and cells at the edges of the board.
    let desk = [
        kept("0a1b2c", "studio-mac", Os::Mac, 2, 1),
        kept("3d4e5f", "air 13", Os::Windows, 0, 0),
        kept("6a7b8c", "책상 위 컴퓨터", Os::Linux, 4, 2),
        kept("9d0e1f", "the \"big\" one", Os::Other, 4, 0),
    ];
    open()
        .keep_desk(&desk)
        .expect("the data folder takes a desk");

    let recalled = open().desk().expect("a kept desk is readable");

    assert_eq!(recalled, desk);
}

pub fn keeping_the_desk_again_replaces_it(open: impl Fn() -> Box<dyn Store>) {
    let first = [
        kept("0a1b2c", "studio-mac", Os::Mac, 2, 1),
        kept("3d4e5f", "air-13", Os::Mac, 3, 1),
    ];
    let second = [kept("0a1b2c", "studio-mac", Os::Mac, 2, 1)];
    let mut store = open();
    store
        .keep_desk(&first)
        .expect("the data folder takes a desk");
    store
        .keep_desk(&second)
        .expect("the data folder takes another desk");

    let recalled = open().desk().expect("a kept desk is readable");

    assert_eq!(recalled, second);
}

pub fn the_desk_and_the_identity_key_are_kept_apart(open: impl Fn() -> Box<dyn Store>) {
    let key = IdentityKey::new(vec![7; 138]);
    let desk = [kept("0a1b2c", "studio-mac", Os::Mac, 2, 1)];
    open()
        .keep_identity_key(&key)
        .expect("the data folder takes a key");
    assert_eq!(open().desk().expect("a desk is readable"), []);

    open()
        .keep_desk(&desk)
        .expect("the data folder takes a desk");

    let mut store = open();
    assert_eq!(
        store.identity_key().expect("a kept key is readable"),
        Some(key)
    );
    assert_eq!(store.desk().expect("a kept desk is readable"), desk);
}
