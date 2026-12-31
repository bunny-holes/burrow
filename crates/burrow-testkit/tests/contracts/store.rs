//! The Store contract, run on the fake: starts on one `MemoryFolder` share what is kept.

use burrow_testkit::{MemoryFolder, contract};

#[test]
fn a_new_store_holds_no_identity_key() {
    let folder = MemoryFolder::new();
    contract::store::a_new_store_holds_no_identity_key(|| Box::new(folder.open()));
}

#[test]
fn a_kept_identity_key_is_there_on_the_next_start() {
    let folder = MemoryFolder::new();
    contract::store::a_kept_identity_key_is_there_on_the_next_start(|| Box::new(folder.open()));
}

#[test]
fn keeping_another_identity_key_replaces_the_first() {
    let folder = MemoryFolder::new();
    contract::store::keeping_another_identity_key_replaces_the_first(|| Box::new(folder.open()));
}

#[test]
fn automatic_updates_keep_the_opt_out() {
    let folder = MemoryFolder::new();
    contract::store::automatic_updates_keep_the_opt_out(|| Box::new(folder.open()));
}

#[test]
fn a_new_store_holds_no_places() {
    let folder = MemoryFolder::new();
    contract::store::a_new_store_holds_no_places(|| Box::new(folder.open()));
}

#[test]
fn kept_places_are_there_on_the_next_start() {
    let folder = MemoryFolder::new();
    contract::store::kept_places_are_there_on_the_next_start(|| Box::new(folder.open()));
}

#[test]
fn keeping_the_places_again_replaces_them() {
    let folder = MemoryFolder::new();
    contract::store::keeping_the_places_again_replaces_them(|| Box::new(folder.open()));
}

#[test]
fn the_places_and_the_identity_key_are_kept_apart() {
    let folder = MemoryFolder::new();
    contract::store::the_places_and_the_identity_key_are_kept_apart(|| Box::new(folder.open()));
}

#[test]
fn a_desk_without_a_place_is_there_on_the_next_start() {
    let folder = MemoryFolder::new();
    contract::store::a_desk_without_a_place_is_there_on_the_next_start(|| Box::new(folder.open()));
}
