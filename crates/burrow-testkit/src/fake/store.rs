//! A `Store` that keeps what it is given in memory, so several starts of the app run in one test.

use std::sync::{Arc, Mutex};

use burrow_app::port::store::{Error, IdentityKey, Store};
use burrow_domain::KeptPlaces;

use super::lock;
use crate::build::kept_at_home;

/// The data folder the starts of one test share. `open` is a start: what an earlier start kept is there for the next.
#[derive(Clone, Default)]
pub struct MemoryFolder {
    automatic_updates: Arc<Mutex<Option<bool>>>,
    identity_key: Arc<Mutex<Option<IdentityKey>>>,
    places: Arc<Mutex<KeptPlaces>>,
}

impl MemoryFolder {
    pub fn new() -> Self {
        Self::default()
    }

    /// A folder in which an earlier start kept one place, `build::kept_at_home`, with this computer alone on its desk.
    pub fn at_home() -> Self {
        let folder = Self::default();
        *lock(&folder.places) = kept_at_home(Vec::new());
        folder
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

    /// The places kept so far; none until some are kept.
    pub fn places(&self) -> KeptPlaces {
        lock(&self.places).clone()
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
    fn automatic_updates(&mut self) -> Result<Option<bool>, Error> {
        if let Refusal::Reading(error) = &self.refusal {
            return Err(error.clone());
        }
        Ok(*lock(&self.folder.automatic_updates))
    }

    fn keep_automatic_updates(&mut self, enabled: bool) -> Result<(), Error> {
        if let Refusal::Keeping(error) = &self.refusal {
            return Err(error.clone());
        }
        *lock(&self.folder.automatic_updates) = Some(enabled);
        Ok(())
    }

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

    fn places(&mut self) -> Result<KeptPlaces, Error> {
        match &self.refusal {
            Refusal::Reading(error) => Err(error.clone()),
            Refusal::None | Refusal::Keeping(_) => Ok(self.folder.places()),
        }
    }

    fn keep_places(&mut self, places: &KeptPlaces) -> Result<(), Error> {
        if let Refusal::Keeping(error) = &self.refusal {
            return Err(error.clone());
        }
        *lock(&self.folder.places) = places.clone();
        Ok(())
    }
}
