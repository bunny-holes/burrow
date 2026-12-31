//! What the app keeps between starts: this computer's identity key, and its places with their desks.

use std::fmt;

use burrow_domain::KeptPlaces;

/// This computer's private key, as the transport makes and reads it (PKCS#8). The app keeps it and never looks inside.
#[derive(Clone, PartialEq, Eq)]
pub struct IdentityKey(Vec<u8>);

impl IdentityKey {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

// By hand, so the key can never reach a log.
impl fmt::Debug for IdentityKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IdentityKey(..)")
    }
}

#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    /// The OS would not let this user read or write where the store keeps things.
    #[error("not allowed to use {0}")]
    PermissionNeeded(String),
    #[error("could not use {0}")]
    Failed(String),
}

pub trait Store: Send {
    /// None until this computer has a saved choice.
    fn automatic_updates(&mut self) -> Result<Option<bool>, Error>;
    fn keep_automatic_updates(&mut self, enabled: bool) -> Result<(), Error>;

    /// The identity key kept at an earlier start; none the first time.
    fn identity_key(&mut self) -> Result<Option<IdentityKey>, Error>;

    /// Keeps the identity key for the next start, readable by this user only. It replaces any kept before.
    fn keep_identity_key(&mut self, key: &IdentityKey) -> Result<(), Error>;

    /// The places kept at an earlier start, with every computer on their desks; none the first time.
    fn places(&mut self) -> Result<KeptPlaces, Error>;

    /// Keeps the places for the next start, readable by this user only. They replace those kept before.
    fn keep_places(&mut self, places: &KeptPlaces) -> Result<(), Error>;
}

#[cfg(test)]
mod tests {
    use super::IdentityKey;

    #[test]
    fn an_identity_key_shows_nothing_of_itself_in_debug() {
        let key = IdentityKey::new(vec![0xAB, 0xCD, 0xEF]);
        let shown = format!("{key:?}");
        assert_eq!(shown, "IdentityKey(..)");
        assert!(!shown.to_lowercase().contains("ab"));
        assert!(!shown.contains("171"));
    }
}
