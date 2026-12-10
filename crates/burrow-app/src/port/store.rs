//! What the app keeps between starts: this computer's identity key and the desk.

use std::fmt;

use burrow_domain::Placed;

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
    /// The identity key kept at an earlier start; none the first time.
    fn identity_key(&mut self) -> Result<Option<IdentityKey>, Error>;

    /// Keeps the identity key for the next start, readable by this user only. It replaces any kept before.
    fn keep_identity_key(&mut self, key: &IdentityKey) -> Result<(), Error>;

    /// The desk kept at an earlier start, every computer on it with its cell; empty the first time.
    fn desk(&mut self) -> Result<Vec<Placed>, Error>;

    /// Keeps the desk for the next start, readable by this user only. It replaces the desk kept before.
    fn keep_desk(&mut self, desk: &[Placed]) -> Result<(), Error>;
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
