//! Where a command puts together what it makes: a folder of its own, which is removed when it ends, however that is.
//! What cargo builds is not in it. That is in `target`, which every command shares and which stays for the next
//! (`builds`).
//!
//! It is the first of `target/jobs/1`, `2` and so on that no other command uses now.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{self, Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::Context as _;

/// Under the repository root, on the same disk as what the commands leave in `target`.
const JOBS: &str = "target/jobs";

/// A program that was just ended may still hold a file for a moment, so removing a folder is tried this often.
const REMOVALS: u32 = 20;
const REMOVAL_PAUSE: Duration = Duration::from_millis(100);

pub(crate) struct Job {
    folder: PathBuf,
    /// Held until the folder is gone. The system lets go of it even when this command is killed.
    _lock: File,
}

impl Job {
    pub(crate) fn begin() -> anyhow::Result<Self> {
        Self::begin_in(Path::new(JOBS))
            .with_context(|| format!("cannot make a folder to work in under {JOBS}"))
    }

    /// Takes the first free folder, and first removes what a killed command left in it.
    fn begin_in(jobs: &Path) -> anyhow::Result<Self> {
        fs::create_dir_all(jobs)?;
        let jobs = path::absolute(jobs)?;
        let mut number = 1;
        let (folder, lock) = loop {
            let lock = File::create(jobs.join(format!("{number}.lock")))?;
            match lock.try_lock() {
                Ok(()) => break (jobs.join(number.to_string()), lock),
                Err(TryLockError::WouldBlock) => number += 1,
                Err(TryLockError::Error(error)) => return Err(error.into()),
            }
        };
        remove(&folder)?;
        fs::create_dir(&folder)?;
        Ok(Self {
            folder,
            _lock: lock,
        })
    }

    /// For what the command makes before it is finished.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Puts `finished`, a file or folder made in this job's folder, at `place`. What was there is put aside first and
    /// comes back when that fails, so a command that fails leaves the last good result.
    pub(crate) fn publish(&self, finished: &Path, place: &Path) -> anyhow::Result<()> {
        let before = self.folder.join("before");
        remove(&before)?;
        let replaces = place.symlink_metadata().is_ok();
        if replaces {
            fs::rename(place, &before)
                .with_context(|| format!("cannot replace {}", place.display()))?;
        }
        let Err(error) = fs::rename(finished, place) else {
            return Ok(());
        };
        if replaces {
            fs::rename(&before, place)
                .with_context(|| format!("cannot put {} back", place.display()))?;
        }
        Err(error)
            .with_context(|| format!("cannot put {} at {}", finished.display(), place.display()))
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Err(error) = remove(&self.folder) {
            eprintln!(
                "{} could not be removed ({error}): the next command removes it",
                self.folder.display()
            );
        }
    }
}

/// Removes a file or folder, if it is there.
fn remove(path: &Path) -> io::Result<()> {
    let mut tries = 1;
    loop {
        let removed = match path.symlink_metadata() {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => Err(error),
            Ok(found) if found.is_dir() => fs::remove_dir_all(path),
            Ok(_) => fs::remove_file(path),
        };
        match removed {
            Ok(()) => return Ok(()),
            Err(error) if tries == REMOVALS => return Err(error),
            Err(_) => thread::sleep(REMOVAL_PAUSE),
        }
        tries += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_at_the_same_time_work_apart_and_the_first_folder_is_used_again()
    -> anyhow::Result<()> {
        let jobs = tempfile::tempdir()?;
        let first = Job::begin_in(jobs.path())?;
        let second = Job::begin_in(jobs.path())?;
        let (one, two) = (first.folder().to_owned(), second.folder().to_owned());
        assert!(one.ends_with("1") && two.ends_with("2"));

        drop(first);
        assert!(!one.exists() && two.exists());

        assert_eq!(Job::begin_in(jobs.path())?.folder(), one);
        Ok(())
    }

    #[test]
    fn what_a_killed_command_left_is_gone_when_the_next_begins() -> anyhow::Result<()> {
        let jobs = tempfile::tempdir()?;
        let left = jobs.path().join("1/Burrow.app");
        fs::create_dir_all(&left)?;
        fs::write(left.join("burrow"), "half")?;

        let job = Job::begin_in(jobs.path())?;

        assert_eq!(fs::read_dir(job.folder())?.count(), 0);
        Ok(())
    }

    #[test]
    fn a_finished_result_replaces_the_one_before_in_whole() -> anyhow::Result<()> {
        let target = tempfile::tempdir()?;
        let place = target.path().join("site");
        fs::create_dir(&place)?;
        fs::write(place.join("gone.html"), "old")?;
        let job = Job::begin_in(&target.path().join("jobs"))?;
        let finished = job.folder().join("site");
        fs::create_dir(&finished)?;
        fs::write(finished.join("index.html"), "new")?;

        job.publish(&finished, &place)?;

        assert_eq!(fs::read_to_string(place.join("index.html"))?, "new");
        assert!(!place.join("gone.html").exists());
        Ok(())
    }

    #[test]
    fn a_result_that_was_never_finished_leaves_the_one_before() -> anyhow::Result<()> {
        let target = tempfile::tempdir()?;
        let place = target.path().join("Burrow.app");
        fs::create_dir(&place)?;
        fs::write(place.join("burrow"), "the last good one")?;
        let job = Job::begin_in(&target.path().join("jobs"))?;

        assert!(
            job.publish(&job.folder().join("Burrow.app"), &place)
                .is_err()
        );

        drop(job);
        assert_eq!(
            fs::read_to_string(place.join("burrow"))?,
            "the last good one"
        );
        Ok(())
    }
}
