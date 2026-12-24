//! Where a command builds: a folder of its own, which its steps share and which is removed when it ends, however that
//! is. So `target` keeps only what the commands made. A whole check alone writes some 4 GB.
//!
//! It is the first of `target/jobs/1`, `2` and so on that no other command uses now, and not a new name each time:
//! sccache knows part of the crates again only at the path they were compiled at. Measured on an M4 Pro on 2026-12-24,
//! the check took 17 to 23 seconds in an empty folder at a path used before, and 36 at another.
//!
//! With `CARGO_TARGET_DIR` set, cargo builds there and it stays, for a cache in CI or for checks in quick succession.

use std::env;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{self, Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::Context as _;

use crate::shell::Cmd;

/// Under the repository root, on the same disk as what the commands leave in `target`.
const JOBS: &str = "target/jobs";

/// A program that was just ended may still hold a file for a moment, so removing a folder is tried this often.
const REMOVALS: u32 = 20;
const REMOVAL_PAUSE: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Profile {
    Debug,
    Release,
}

impl Profile {
    /// The folder cargo puts the profile's files in.
    fn folder(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}

pub(crate) struct Job {
    folder: PathBuf,
    built: Built,
    /// Held until the folder is gone. The system lets go of it even when this command is killed.
    _lock: File,
}

/// Where cargo builds.
enum Built {
    /// In the job's folder, and gone with it.
    Here(PathBuf),
    /// In the folder `CARGO_TARGET_DIR` names, which is the caller's.
    Kept(PathBuf),
}

impl Job {
    pub(crate) fn begin() -> anyhow::Result<Self> {
        let kept = env::var_os("CARGO_TARGET_DIR").filter(|folder| !folder.is_empty());
        Self::begin_in(Path::new(JOBS), kept.map(PathBuf::from))
            .with_context(|| format!("cannot make a folder to build in under {JOBS}"))
    }

    /// Takes the first free folder, and first removes what a killed command left in it.
    pub(crate) fn begin_in(jobs: &Path, kept: Option<PathBuf>) -> anyhow::Result<Self> {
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
        let built = match kept {
            Some(kept) => Built::Kept(kept),
            None => Built::Here(folder.join("build")),
        };
        Ok(Self {
            folder,
            built,
            _lock: lock,
        })
    }

    /// For what the command makes before it is finished.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// `cargo <verb> <args>`, building in this job's folder.
    pub(crate) fn cargo(&self, verb: &[&str], args: &[&str]) -> Cmd {
        let mut words = vec!["cargo".to_owned()];
        words.extend(verb.iter().map(|&word| word.to_owned()));
        // As arguments: sccache takes every `CARGO_` variable for part of what is compiled.
        let folder = match &self.built {
            Built::Here(folder) => {
                // Only a later build in the same folder could use it, and sccache keeps no crate compiled with it.
                words.extend(["--config".to_owned(), "build.incremental=false".to_owned()]);
                folder
            }
            Built::Kept(folder) => folder,
        };
        words.extend([
            "--target-dir".to_owned(),
            folder.to_string_lossy().into_owned(),
        ]);
        words.extend(args.iter().map(|&word| word.to_owned()));
        Cmd::new(words)
    }

    /// Where cargo puts a program it built.
    pub(crate) fn program(&self, profile: Profile, name: &str) -> PathBuf {
        let (Built::Here(folder) | Built::Kept(folder)) = &self.built;
        folder
            .join(profile.folder())
            .join(format!("{name}{}", env::consts::EXE_SUFFIX))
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
    fn commands_at_the_same_time_build_apart_and_the_first_folder_is_used_again()
    -> anyhow::Result<()> {
        let jobs = tempfile::tempdir()?;
        let first = Job::begin_in(jobs.path(), None)?;
        let second = Job::begin_in(jobs.path(), None)?;
        let (one, two) = (first.folder().to_owned(), second.folder().to_owned());
        assert!(one.ends_with("1") && two.ends_with("2"));

        drop(first);
        assert!(!one.exists() && two.exists());

        assert_eq!(Job::begin_in(jobs.path(), None)?.folder(), one);
        Ok(())
    }

    #[test]
    fn what_a_killed_command_left_is_gone_when_the_next_begins() -> anyhow::Result<()> {
        let jobs = tempfile::tempdir()?;
        let left = jobs.path().join("1/build/debug");
        fs::create_dir_all(&left)?;
        fs::write(left.join("burrow"), "half")?;

        let job = Job::begin_in(jobs.path(), None)?;

        assert_eq!(fs::read_dir(job.folder())?.count(), 0);
        Ok(())
    }

    #[test]
    fn cargo_builds_in_the_folder_of_the_job_unless_the_caller_keeps_one() -> anyhow::Result<()> {
        let jobs = tempfile::tempdir()?;
        let job = Job::begin_in(jobs.path(), None)?;
        let folder = job.folder().join("build");
        assert_eq!(
            job.cargo(&["nextest", "run"], &["--workspace"]),
            Cmd::new([
                "cargo",
                "nextest",
                "run",
                "--config",
                "build.incremental=false",
                "--target-dir",
                &folder.to_string_lossy(),
                "--workspace",
            ])
        );
        assert!(job.program(Profile::Debug, "burrow").starts_with(&folder));

        let kept = Job::begin_in(jobs.path(), Some("target".into()))?;
        assert_eq!(
            kept.cargo(&["build"], &["--locked"]),
            Cmd::new(["cargo", "build", "--target-dir", "target", "--locked"])
        );
        assert!(
            kept.program(Profile::Release, "burrow")
                .starts_with("target/release")
        );
        Ok(())
    }

    #[test]
    fn a_finished_result_replaces_the_one_before_in_whole() -> anyhow::Result<()> {
        let target = tempfile::tempdir()?;
        let place = target.path().join("site");
        fs::create_dir(&place)?;
        fs::write(place.join("gone.html"), "old")?;
        let job = Job::begin_in(&target.path().join("jobs"), None)?;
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
        let job = Job::begin_in(&target.path().join("jobs"), None)?;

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
