//! The Store contract. What one start keeps, the next start finds; keeping again replaces what was kept.
//!
//! Each check takes `open`, which opens the store on the same data folder. Calling it again is the next start.

use burrow_app::port::store::{IdentityKey, Store};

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
