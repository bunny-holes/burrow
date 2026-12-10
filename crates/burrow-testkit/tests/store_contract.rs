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
fn a_new_store_holds_no_desk() {
    let folder = MemoryFolder::new();
    contract::store::a_new_store_holds_no_desk(|| Box::new(folder.open()));
}

#[test]
fn a_kept_desk_is_there_on_the_next_start() {
    let folder = MemoryFolder::new();
    contract::store::a_kept_desk_is_there_on_the_next_start(|| Box::new(folder.open()));
}

#[test]
fn keeping_the_desk_again_replaces_it() {
    let folder = MemoryFolder::new();
    contract::store::keeping_the_desk_again_replaces_it(|| Box::new(folder.open()));
}

#[test]
fn the_desk_and_the_identity_key_are_kept_apart() {
    let folder = MemoryFolder::new();
    contract::store::the_desk_and_the_identity_key_are_kept_apart(|| Box::new(folder.open()));
}
