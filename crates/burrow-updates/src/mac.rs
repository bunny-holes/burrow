use std::fs::{self, Permissions};
#[cfg(test)]
use std::io;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use burrow_app::port::updates::{Error, Release};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use tempfile::TempDir;
use tokio::process::Command;

use crate::github;
use crate::supported::{local_error, public_key};

const VERSION: &str = "Contents/Resources/Burrow.version";
const PROGRAM: &str = "Contents/MacOS/burrow";

#[derive(Clone)]
pub(crate) struct Installation {
    bundle: PathBuf,
    inode: u64,
    key: [u8; 32],
    pub(crate) release: Release,
}

impl Installation {
    pub(crate) fn here() -> Option<Self> {
        let key = public_key()?;
        let exe = std::env::current_exe().ok()?;
        let bundle = exe.ancestors().nth(3)?;
        // Only the distribution task marks a bundle with its full version, including the preview number.
        let version = env!("CARGO_PKG_VERSION");
        if !bundle.ends_with("Burrow.app")
            || exe != bundle.join(PROGRAM)
            || fs::read_to_string(bundle.join(VERSION)).ok()? != version
        {
            return None;
        }
        Some(Self {
            bundle: bundle.to_owned(),
            inode: bundle.symlink_metadata().ok()?.ino(),
            key,
            release: github::parse(version)?,
        })
    }

    pub(crate) async fn prepare(&self, release: Release) -> Result<TempDir, Error> {
        // A private sibling keeps the exchange on one volume. No installer ever runs as root.
        let parent = self.bundle.parent().ok_or(Error::Install)?;
        let stage = tempfile::Builder::new()
            .prefix(".burrow-update-")
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(parent)
            .map_err(|error| local_error(&error))?;
        let zip = stage.path().join("update.zip");
        github::download(release, &self.key, &zip).await?;
        run(Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&zip)
            .arg(stage.path()))
        .await?;
        let bundle = stage.path().join("Burrow.app");
        if !bundle.symlink_metadata().is_ok_and(|m| m.is_dir())
            || !bundle
                .join(PROGRAM)
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
            || fs::read_to_string(bundle.join(VERSION)).map_err(|error| local_error(&error))?
                != github::number(release)
        {
            return Err(Error::Invalid);
        }
        run(Command::new("/usr/bin/codesign")
            .args([
                "--verify",
                "--strict",
                "--architecture",
                "arm64",
                "-R=identifier \"io.github.bunny-holes.burrow\"",
            ])
            .arg(&bundle))
        .await?;
        Ok(stage)
    }

    pub(crate) fn install(&self, stage: &TempDir) -> Result<(), Error> {
        // Someone may have replaced the app by hand while the download was in flight.
        if self
            .bundle
            .symlink_metadata()
            .map_err(|error| local_error(&error))?
            .ino()
            != self.inode
        {
            return Err(Error::Install);
        }
        // Either the complete old bundle or the complete new one is always at the launch path.
        renameat_with(
            CWD,
            stage.path().join("Burrow.app"),
            CWD,
            &self.bundle,
            RenameFlags::EXCHANGE,
        )
        .map_err(|error| local_error(&error.into()))
    }
}

async fn run(command: &mut Command) -> Result<(), Error> {
    let status = tokio::time::timeout(
        Duration::from_secs(60),
        command
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status(),
    )
    .await
    .map_err(|_| Error::Install)?
    .map_err(|error| local_error(&error))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_updates_exchange_whole_bundles_at_the_same_launch_path() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let bundle = root.path().join("Burrow.app");
        fs::create_dir(&bundle)?;
        fs::write(bundle.join("old"), "old")?;
        let installation = Installation {
            inode: bundle.metadata()?.ino(),
            bundle: bundle.clone(),
            release: github::parse("2.0.0-next.1").expect("preview"),
            key: [0; 32],
        };
        let stage = tempfile::tempdir_in(root.path())?;
        assert!(installation.install(&stage).is_err());
        assert!(bundle.join("old").exists());
        let next = stage.path().join("Burrow.app");
        fs::create_dir(&next)?;
        fs::write(next.join("new"), "new")?;
        assert_eq!(installation.install(&stage), Ok(()));
        assert!(bundle.join("new").exists() && next.join("old").exists());
        Ok(())
    }
}
