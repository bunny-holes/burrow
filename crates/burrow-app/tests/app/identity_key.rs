//! Which identity key a start uses: the kept one, or a new one that is kept at once.

use burrow_app::identity_key;
use burrow_app::port::store::{Error, IdentityKey, Store};
use burrow_testkit::{FakeStore, MemoryFolder};

fn a_key() -> IdentityKey {
    IdentityKey::new(vec![1, 2, 3])
}

fn never_made() -> Result<IdentityKey, Error> {
    panic!("a key was made when none was needed");
}

#[test]
fn the_first_start_makes_a_key_and_keeps_it() {
    let folder = MemoryFolder::new();
    let mut made = 0;

    let key = identity_key(&mut folder.open(), || {
        made += 1;
        Ok::<_, Error>(a_key())
    })
    .expect("a new folder takes a key");

    assert_eq!(made, 1);
    assert_eq!(key, a_key());
    assert_eq!(folder.identity_key(), Some(a_key()));
}

#[test]
fn a_later_start_takes_the_kept_key_and_makes_none() {
    let folder = MemoryFolder::new();
    folder
        .open()
        .keep_identity_key(&a_key())
        .expect("a memory folder keeps a key");

    let key = identity_key(&mut folder.open(), never_made).expect("the kept key is read");

    assert_eq!(key, a_key());
}

#[test]
fn a_kept_key_that_cannot_be_read_is_an_error_and_no_new_key_is_made() {
    let refusal = Error::Failed("identity.key".into());
    let mut store = FakeStore::unreadable(refusal.clone());

    let result = identity_key(&mut store, never_made);

    assert_eq!(result, Err(refusal));
}

#[test]
fn a_key_that_cannot_be_kept_is_an_error() {
    let refusal = Error::PermissionNeeded("the data folder".into());
    let mut store = FakeStore::read_only(refusal.clone());

    let result = identity_key(&mut store, || Ok::<_, Error>(a_key()));

    assert_eq!(result, Err(refusal));
}
