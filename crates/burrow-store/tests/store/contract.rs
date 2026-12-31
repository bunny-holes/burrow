//! The Store contract, run on the real files. Every start opens the same temporary folder.

use burrow_store::FileStore;
use burrow_testkit::contract;
use tempfile::TempDir;

#[test]
fn a_new_store_holds_no_identity_key() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::a_new_store_holds_no_identity_key(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn a_kept_identity_key_is_there_on_the_next_start() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::a_kept_identity_key_is_there_on_the_next_start(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn keeping_another_identity_key_replaces_the_first() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::keeping_another_identity_key_replaces_the_first(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn automatic_updates_keep_the_opt_out() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::automatic_updates_keep_the_opt_out(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn a_new_store_holds_no_places() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::a_new_store_holds_no_places(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn kept_places_are_there_on_the_next_start() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::kept_places_are_there_on_the_next_start(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn keeping_the_places_again_replaces_them() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::keeping_the_places_again_replaces_them(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn the_places_and_the_identity_key_are_kept_apart() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::the_places_and_the_identity_key_are_kept_apart(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}

#[test]
fn a_desk_without_a_place_is_there_on_the_next_start() {
    let folder = TempDir::new().expect("a temporary folder is made");
    contract::store::a_desk_without_a_place_is_there_on_the_next_start(|| {
        Box::new(FileStore::at(folder.path().to_owned()))
    });
}
