use crate::port::store::{self, IdentityKey, Store};

/// This computer's identity key: the one kept at an earlier start, or a new one made by `make` and kept at once. A kept
/// key that cannot be read is an error and never quietly replaced: a new key is a new fingerprint, and every computer
/// that trusted this one would have to place it again.
pub fn identity_key<E: From<store::Error>>(
    store: &mut dyn Store,
    make: impl FnOnce() -> Result<IdentityKey, E>,
) -> Result<IdentityKey, E> {
    if let Some(kept) = store.identity_key()? {
        tracing::info!("found the identity key kept at an earlier start");
        return Ok(kept);
    }
    let new_key = make()?;
    store.keep_identity_key(&new_key)?;
    tracing::info!("made a new identity key and kept it");
    Ok(new_key)
}
