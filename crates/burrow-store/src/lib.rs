//! The Store port on a folder only its owner can read: this user's data folder on macOS and Linux, this computer's
//! under `ProgramData` on Windows. Files are written whole or not at all.

#![deny(unsafe_code)]

mod desk_file;
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Win32 has no safe binding for making a folder with its access list, nor for reading its owner"
)]
mod this_computer;

use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use burrow_app::port::store::{Error, IdentityKey, Store};
use burrow_domain::KeptPlaces;
use etcetera::app_strategy::{AppStrategy, AppStrategyArgs, choose_native_strategy};
use tempfile::NamedTempFile;

const IDENTITY_KEY_FILE: &str = "identity.key";
const AUTOMATIC_UPDATES: &str = "automatic-updates";
const DESK_FILE: &str = "desk.toml";
/// Empty: only the lock on it says anything.
const CLAIM_FILE: &str = "burrow.lock";
const TOP_LEVEL_DOMAIN: &str = "io.github";
const AUTHOR: &str = "bunny-holes";

/// A `Store` of files in one folder.
pub struct FileStore {
    folder: PathBuf,
}

/// A folder kept to one process, for as long as this is held. The system lets go of it when the process ends, however it
/// ends, so none is left behind.
#[derive(Debug)]
pub struct Claim {
    _locked: File,
}

/// Why a folder was not claimed.
#[derive(Debug, thiserror::Error)]
pub enum ClaimError {
    #[error("another process has the folder")]
    Taken,
    /// Whether another has it cannot be told, as on a disk without locks.
    #[error(transparent)]
    Failed(#[from] Error),
}

impl FileStore {
    /// The store in this user's data folder for `app_name`: `~/Library/Application Support/io.github.bunny-holes.<app>`
    /// on macOS, `%APPDATA%\bunny-holes\<app>\data` on Windows, `~/.local/share/<app>` elsewhere. Nothing is made yet.
    pub fn in_data_folder(app_name: &str) -> Result<Self, Error> {
        let strategy = choose_native_strategy(AppStrategyArgs {
            top_level_domain: TOP_LEVEL_DOMAIN.into(),
            author: AUTHOR.into(),
            app_name: app_name.into(),
        })
        .map_err(|_| Error::Failed("no home folder".into()))?;
        Ok(Self::at(strategy.data_dir()))
    }

    /// The store in `folder`, which is made when the first thing is kept.
    pub fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The folder this store keeps its files in.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Keeps the folder to this process until the claim is dropped (#72). It holds no other process off the files: a
    /// Burrow asks for it before it uses them.
    pub fn claim(&self) -> Result<Claim, ClaimError> {
        let path = self.folder.join(CLAIM_FILE);
        let failed = |error: &io::Error| ClaimError::Failed(translate(&path, error));
        make_private_folder(&self.folder).map_err(|error| failed(&error))?;
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|error| failed(&error))?;
        match file.try_lock() {
            Ok(()) => Ok(Claim { _locked: file }),
            Err(TryLockError::WouldBlock) => Err(ClaimError::Taken),
            Err(TryLockError::Error(error)) => Err(failed(&error)),
        }
    }

    fn identity_key_path(&self) -> PathBuf {
        self.folder.join(IDENTITY_KEY_FILE)
    }

    fn desk_path(&self) -> PathBuf {
        self.folder.join(DESK_FILE)
    }

    fn write_whole(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        make_private_folder(&self.folder)?;
        // Made readable by its owner alone on unix; it is renamed over the old file only once it is on the disk.
        let mut temporary = NamedTempFile::new_in(&self.folder)?;
        temporary.write_all(bytes)?;
        temporary.as_file().sync_all()?;
        temporary.persist(path).map_err(|failed| failed.error)?;
        Ok(())
    }
}

impl Store for FileStore {
    fn automatic_updates(&mut self) -> Result<Option<bool>, Error> {
        let path = self.folder.join(AUTOMATIC_UPDATES);
        match fs::read(&path) {
            Ok(bytes) => match bytes.as_slice() {
                b"on\n" => Ok(Some(true)),
                b"off\n" => Ok(Some(false)),
                _ => Err(Error::Failed("invalid automatic update setting".into())),
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(translate(&path, &error)),
        }
    }

    fn keep_automatic_updates(&mut self, enabled: bool) -> Result<(), Error> {
        let path = self.folder.join(AUTOMATIC_UPDATES);
        self.write_whole(&path, if enabled { b"on\n" } else { b"off\n" })
            .map_err(|error| translate(&path, &error))
    }

    fn identity_key(&mut self) -> Result<Option<IdentityKey>, Error> {
        let path = self.identity_key_path();
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(IdentityKey::new(bytes))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(translate(&path, &error)),
        }
    }

    fn keep_identity_key(&mut self, key: &IdentityKey) -> Result<(), Error> {
        let path = self.identity_key_path();
        self.write_whole(&path, key.as_bytes())
            .map_err(|error| translate(&path, &error))
    }

    fn places(&mut self) -> Result<KeptPlaces, Error> {
        let path = self.desk_path();
        match fs::read_to_string(&path) {
            Ok(text) => desk_file::read(&text, &path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(KeptPlaces::default()),
            Err(error) => Err(translate(&path, &error)),
        }
    }

    fn keep_places(&mut self, places: &KeptPlaces) -> Result<(), Error> {
        let path = self.desk_path();
        let text = desk_file::write(places, &path)?;
        self.write_whole(&path, text.as_bytes())
            .map_err(|error| translate(&path, &error))
    }
}

/// Says where and what went wrong; never what was being kept.
fn translate(path: &Path, error: &io::Error) -> Error {
    let what = format!("{}: {error}", path.display());
    if error.kind() == io::ErrorKind::PermissionDenied {
        Error::PermissionNeeded(what)
    } else {
        Error::Failed(what)
    }
}

#[cfg(unix)]
fn make_private_folder(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    // A folder made by an earlier version, or by hand, may be open to others.
    fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
}

// The data folder is under the user's profile (%APPDATA%), whose inherited ACL already lets only that user, the
// administrators and the system in; a file made there is as private as the profile is, so there is nothing to set.
#[cfg(not(unix))]
fn make_private_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)
}

// These checks are of unix permissions: on Windows the profile's ACL keeps the folder private (`make_private_folder`).
#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn mode_of(path: &Path) -> u32 {
        fs::metadata(path)
            .expect("the path was made")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn the_folder_and_the_key_are_for_the_owner_only() {
        let root = tempfile::TempDir::new().expect("a temporary folder is made");
        let folder = root.path().join("burrow");
        let mut store = FileStore::at(folder.clone());

        store
            .keep_identity_key(&IdentityKey::new(vec![1, 2, 3]))
            .expect("the folder takes a key");

        assert_eq!(mode_of(&folder), 0o700);
        assert_eq!(mode_of(&folder.join(IDENTITY_KEY_FILE)), 0o600);
    }

    #[test]
    fn the_desk_file_is_for_its_owner_only() {
        let root = tempfile::TempDir::new().expect("a temporary folder is made");
        let folder = root.path().join("burrow");
        let mut store = FileStore::at(folder.clone());

        store
            .keep_places(&KeptPlaces::default())
            .expect("the folder takes the places");

        assert_eq!(mode_of(&folder.join(DESK_FILE)), 0o600);
    }

    #[test]
    fn a_folder_is_claimed_once_until_the_claim_is_let_go_of() {
        let root = tempfile::TempDir::new().expect("a temporary folder is made");
        let folder = root.path().join("burrow");

        let claim = FileStore::at(folder.clone()).claim();
        assert!(claim.is_ok(), "{claim:?}");
        let another = FileStore::at(folder.clone()).claim();
        assert!(matches!(another, Err(ClaimError::Taken)), "{another:?}");
        assert_eq!(mode_of(&folder), 0o700);

        drop(claim);
        let next = FileStore::at(folder).claim();
        assert!(next.is_ok(), "{next:?}");
    }

    #[test]
    fn a_folder_this_user_may_not_read_needs_permission() {
        let root = tempfile::TempDir::new().expect("a temporary folder is made");
        let folder = root.path().join("burrow");
        FileStore::at(folder.clone())
            .keep_identity_key(&IdentityKey::new(vec![1, 2, 3]))
            .expect("the folder takes a key");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o000))
            .expect("the folder is closed");

        let read = FileStore::at(folder.clone()).identity_key();

        // So that the temporary folder can be removed, whatever the check found.
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))
            .expect("the folder is opened again");
        assert!(matches!(read, Err(Error::PermissionNeeded(_))), "{read:?}");
    }
}
