//! A `Store` that keeps what it is given in memory, so several starts of the app run in one test.

use std::sync::{Arc, Mutex};

use burrow_app::port::store::{Error, IdentityKey, Store};
use burrow_domain::Placed;

use super::lock;

/// The data folder the starts of one test share. `open` is a start: what an earlier start kept is there for the next.
#[derive(Clone, Default)]
pub struct MemoryFolder {
    identity_key: Arc<Mutex<Option<IdentityKey>>>,
    desk: Arc<Mutex<Vec<Placed>>>,
}

impl MemoryFolder {
    pub fn new() -> Self {
        Self::default()
    }

    /// A store on this folder, as one more start of the app would open it.
    pub fn open(&self) -> FakeStore {
        FakeStore {
            folder: self.clone(),
            refusal: Refusal::None,
        }
    }

    /// The identity key kept so far, if any.
    pub fn identity_key(&self) -> Option<IdentityKey> {
        lock(&self.identity_key).clone()
    }

    /// The desk kept so far; empty until one is kept.
    pub fn desk(&self) -> Vec<Placed> {
        lock(&self.desk).clone()
    }
}

/// A `Store` on a `MemoryFolder`.
pub struct FakeStore {
    folder: MemoryFolder,
    refusal: Refusal,
}

enum Refusal {
    None,
    Reading(Error),
    Keeping(Error),
}

impl FakeStore {
    /// Reading fails with `error`, as when a kept key cannot be read.
    pub fn unreadable(error: Error) -> Self {
        Self {
            refusal: Refusal::Reading(error),
            ..MemoryFolder::new().open()
        }
    }

    /// Nothing is kept yet and keeping fails with `error`, as when the data folder cannot be written.
    pub fn read_only(error: Error) -> Self {
        Self {
            refusal: Refusal::Keeping(error),
            ..MemoryFolder::new().open()
        }
    }
}

impl Store for FakeStore {
    fn identity_key(&mut self) -> Result<Option<IdentityKey>, Error> {
        match &self.refusal {
            Refusal::Reading(error) => Err(error.clone()),
            Refusal::None | Refusal::Keeping(_) => Ok(self.folder.identity_key()),
        }
    }

    fn keep_identity_key(&mut self, key: &IdentityKey) -> Result<(), Error> {
        if let Refusal::Keeping(error) = &self.refusal {
            return Err(error.clone());
        }
        *lock(&self.folder.identity_key) = Some(key.clone());
        Ok(())
    }

    fn desk(&mut self) -> Result<Vec<Placed>, Error> {
        match &self.refusal {
            Refusal::Reading(error) => Err(error.clone()),
            Refusal::None | Refusal::Keeping(_) => Ok(self.folder.desk()),
        }
    }

    fn keep_desk(&mut self, desk: &[Placed]) -> Result<(), Error> {
        if let Refusal::Keeping(error) = &self.refusal {
            return Err(error.clone());
        }
        *lock(&self.folder.desk) = desk.to_vec();
        Ok(())
    }
}
