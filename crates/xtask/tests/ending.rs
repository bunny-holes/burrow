//! How a command ends: whatever happens, it removes the folder it built in, and nothing it started goes on. A script named
//! `cargo` stands in for the real one and says where it was told to build.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail, ensure};
use rustix::process::{Pid, Signal, kill_process, test_kill_process};
use tempfile::TempDir;

/// Long enough for any machine; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(10);

/// `cargo verify`, whose Clippy does `clippy` once it left something in the folder it is to build in.
struct Verify {
    command: Child,
    /// Where the script leaves its notes.
    notes: TempDir,
}

impl Verify {
    fn start(clippy: &str) -> anyhow::Result<Self> {
        let notes = tempfile::tempdir()?;
        let script = format!(
            r#"#!/bin/sh
[ "$1" = clippy ] || exit 0
while [ "$1" != --target-dir ]; do shift; done
mkdir -p "$2" && echo half > "$2/burrow"
cd "$(dirname "$0")" && echo "$2" > folder
{clippy}
"#
        );
        let cargo = notes.path().join("cargo");
        fs::write(&cargo, script)?;
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755))?;
        let path = std::env::var("PATH")?;
        let command = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("verify")
            .env("PATH", format!("{}:{path}", notes.path().display()))
            .env_remove("CARGO_TARGET_DIR")
            .spawn()?;
        Ok(Self { command, notes })
    }

    /// What the script noted in `file`, once it did.
    fn note(&self, file: &str) -> anyhow::Result<String> {
        let file = self.notes.path().join(file);
        wait_until(&format!("a note in {}", file.display()), || {
            fs::read_to_string(&file).is_ok_and(|text| text.ends_with('\n'))
        })?;
        Ok(fs::read_to_string(file)?.trim().to_owned())
    }

    /// The code the command ended with. One that goes on is ended here, and the test fails.
    fn code(&mut self) -> anyhow::Result<Option<i32>> {
        let began = Instant::now();
        loop {
            if let Some(status) = self.command.try_wait()? {
                return Ok(status.code());
            }
            if began.elapsed() > PATIENCE {
                self.command.kill()?;
                bail!("the command went on");
            }
            thread::sleep(PAUSE);
        }
    }

    /// The folder of the job, which holds the one cargo builds in.
    fn folder(&self) -> anyhow::Result<PathBuf> {
        let build = PathBuf::from(self.note("folder")?);
        Ok(build.parent().context("it is in a folder")?.to_owned())
    }
}

fn wait_until(what: &str, ready: impl Fn() -> bool) -> anyhow::Result<()> {
    let began = Instant::now();
    while !ready() {
        ensure!(began.elapsed() < PATIENCE, "no {what} came");
        thread::sleep(PAUSE);
    }
    Ok(())
}

fn is_gone(folder: &Path) -> bool {
    !folder.exists()
}

#[test]
fn a_command_told_to_stop_ends_all_it_started_and_removes_its_folder() -> anyhow::Result<()> {
    // As cargo does with rustc, it starts another program and waits for it.
    let mut verify = Verify::start("sleep 60 & echo $! > started; wait")?;
    let started: i32 = verify.note("started")?.parse()?;
    let started = Pid::from_raw(started).context("a process has a number")?;
    let folder = verify.folder()?;
    assert!(folder.join("build/burrow").exists());

    kill_process(Pid::from_child(&verify.command), Signal::TERM)?;

    // As a shell says it of a program that signal 15 ended.
    assert_eq!(verify.code()?, Some(128 + 15));
    assert!(is_gone(&folder), "{} is left", folder.display());
    wait_until("end of what cargo started", || {
        test_kill_process(started).is_err()
    })
}

#[test]
fn a_command_that_fails_removes_its_folder_too() -> anyhow::Result<()> {
    let mut verify = Verify::start("exit 101")?;

    assert_eq!(verify.code()?, Some(1));
    let folder = verify.folder()?;
    assert!(is_gone(&folder), "{} is left", folder.display());
    Ok(())
}
