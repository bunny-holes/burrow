//! A service update stays under Program Files. Windows lets a running program move but refuses to overwrite it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use burrow_app::port::updates::{Error, Release};
use tempfile::TempDir;
use tokio::process::Command;

use crate::github;
use crate::supported::{local_error, public_key};

const PROGRAM: &str = "burrow.exe";
const TERMINAL: &str = "burrow.com";

pub(crate) type ForTerminal = fn(&[u8]) -> Option<Vec<u8>>;

#[derive(Clone)]
pub(crate) struct Installation {
    folder: PathBuf,
    modified: SystemTime,
    key: [u8; 32],
    pub(crate) release: Release,
    for_terminal: ForTerminal,
}

impl Installation {
    pub(crate) fn here(for_terminal: ForTerminal) -> Option<Self> {
        let key = public_key()?;
        let folder = PathBuf::from(std::env::var_os("ProgramFiles")?).join("Burrow");
        let program = std::env::current_exe().ok()?;
        if program != folder.join(PROGRAM) {
            return None;
        }
        Some(Self {
            folder,
            modified: program.metadata().ok()?.modified().ok()?,
            key,
            release: github::parse(env!("CARGO_PKG_VERSION"))?,
            for_terminal,
        })
    }

    pub(crate) async fn prepare(&self, release: Release) -> Result<TempDir, Error> {
        let stage = tempfile::Builder::new()
            .prefix(".update-")
            .tempdir_in(&self.folder)
            .map_err(|error| local_error(&error))?;
        let program = stage.path().join(PROGRAM);
        github::download(release, &self.key, &program).await?;
        // Only an authenticated program is ever asked to identify itself. This also checks its runtime loads.
        let output = tokio::time::timeout(
            Duration::from_secs(15),
            Command::new(&program)
                .arg("--version")
                .kill_on_drop(true)
                .output(),
        )
        .await
        .map_err(|_| Error::Invalid)?
        .map_err(|_| Error::Invalid)?;
        if !output.status.success()
            || output.stdout != format!("Burrow {}\n", github::number(release)).as_bytes()
        {
            return Err(Error::Invalid);
        }
        let bytes = tokio::fs::read(program)
            .await
            .map_err(|error| local_error(&error))?;
        let terminal = (self.for_terminal)(&bytes).ok_or(Error::Invalid)?;
        tokio::fs::write(stage.path().join(TERMINAL), terminal)
            .await
            .map_err(|error| local_error(&error))?;
        Ok(stage)
    }

    pub(crate) fn install(&self, stage: &TempDir) -> Result<(), Error> {
        let current = self
            .folder
            .join(PROGRAM)
            .metadata()
            .and_then(|m| m.modified());
        if current.ok() != Some(self.modified) {
            return Err(Error::Install);
        }
        replace_pair(&self.folder, stage.path()).map_err(|error| local_error(&error))
    }
}

/// Install the console copy first. The service only sees the new program once both are ready.
fn replace_pair(folder: &Path, stage: &Path) -> io::Result<()> {
    let terminal = folder.join(TERMINAL);
    let previous = replace(&terminal, &stage.join(TERMINAL))?;
    if let Err(error) = replace(&folder.join(PROGRAM), &stage.join(PROGRAM)) {
        fs::rename(previous, terminal)?;
        return Err(error);
    }
    Ok(())
}

/// Each program has just one predecessor. It can remain mapped until a window or terminal exits.
fn replace(current: &Path, incoming: &Path) -> io::Result<PathBuf> {
    let previous = current.with_added_extension("old");
    fs::rename(current, &previous)?;
    if let Err(error) = fs::rename(incoming, current) {
        fs::rename(previous, current)?;
        return Err(error);
    }
    Ok(previous)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_updates_replace_a_running_program_and_restore_both_files_on_failure()
    -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let stage = tempfile::tempdir_in(folder.path())?;
        let program = folder.path().join(PROGRAM);
        let terminal = folder.path().join(TERMINAL);
        fs::copy(
            std::env::var_os("SystemRoot")
                .map(PathBuf::from)
                .expect("Windows")
                .join("System32")
                .join("ping.exe"),
            &program,
        )?;
        fs::write(&terminal, b"old console")?;
        fs::write(stage.path().join(TERMINAL), b"new console")?;
        let mut running = std::process::Command::new(&program)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()?;
        let result = (|| -> io::Result<()> {
            assert!(replace_pair(folder.path(), stage.path()).is_err());
            assert_eq!(fs::read(&terminal)?, b"old console");
            assert!(program.exists());
            fs::write(stage.path().join(TERMINAL), b"new console")?;
            fs::write(stage.path().join(PROGRAM), b"new window")?;
            replace_pair(folder.path(), stage.path())?;
            assert_eq!(fs::read(&terminal)?, b"new console");
            assert_eq!(fs::read(program)?, b"new window");
            Ok(())
        })();
        let _ = running.kill();
        running.wait()?;
        result
    }
}
