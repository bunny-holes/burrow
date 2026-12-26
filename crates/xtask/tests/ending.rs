//! How a command ends: whatever happens, nothing it started goes on, and the folder it worked in is removed. A script
//! named `cargo` stands in for the real one.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail, ensure};
use tempfile::TempDir;

/// Long enough for any machine; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(10);

/// `cargo xtask desktop` under way.
struct Desktop {
    command: Child,
    /// Where the script leaves its notes.
    notes: TempDir,
}

impl Desktop {
    /// The script answers `cargo metadata` as cargo does. For `cargo build` it says that a program is there, as cargo does,
    /// and goes on with `at_work`. The rest it lets succeed.
    fn start(at_work: &str) -> anyhow::Result<Self> {
        let notes = tempfile::tempdir()?;
        let script = format!(
            r#"#!/bin/sh
[ "$1" = metadata ] && exec "{cargo}" "$@"
[ "$1" = build ] || exit 0
cd "$(dirname "$0")"
echo half > {program}
echo "{{\"reason\":\"compiler-artifact\",\"executable\":\"$PWD/{program}\"}}"
{at_work}
"#,
            cargo = env!("CARGO"),
            program = program(notes.path())?,
        );
        let cargo = notes.path().join("cargo");
        fs::write(&cargo, script)?;
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755))?;
        let path = std::env::var("PATH")?;
        let command = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("desktop")
            .env("PATH", format!("{}:{path}", notes.path().display()))
            // What it sweeps is not what the tests are built in.
            .env("CARGO_TARGET_DIR", notes.path().join("target"))
            // So that a Mac's keychain is not asked.
            .env("BURROW_SIGN_IDENTITY", "nobody")
            .spawn()?;
        Ok(Self { command, notes })
    }

    /// The process the script started, once it did.
    fn started(&self) -> anyhow::Result<String> {
        let note = self.notes.path().join("started");
        wait_until("process of the script", || {
            fs::read_to_string(&note).is_ok_and(|text| text.ends_with('\n'))
        })?;
        Ok(fs::read_to_string(note)?.trim().to_owned())
    }

    /// The copy of the program that the command made in the folder it works in, once it did.
    fn copy(&self) -> anyhow::Result<PathBuf> {
        let jobs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/jobs");
        let program = program(self.notes.path())?;
        let copy = || {
            let folders = fs::read_dir(&jobs).into_iter().flatten().flatten();
            let mut copies = folders.map(|folder| folder.path().join(program));
            copies.find(|copy| copy.exists())
        };
        wait_until("copy of the program", || copy().is_some())?;
        copy().context("the copy was there")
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

    fn stop(&self) -> anyhow::Result<()> {
        ensure!(kill("TERM", &self.command.id().to_string()), "it had ended");
        Ok(())
    }
}

/// A name for the program that no other test has.
fn program(notes: &Path) -> anyhow::Result<&str> {
    let name = notes.file_name().and_then(|name| name.to_str());
    name.map(|name| name.trim_start_matches('.'))
        .context("a temporary folder has a name")
}

fn wait_until(what: &str, ready: impl Fn() -> bool) -> anyhow::Result<()> {
    let began = Instant::now();
    while !ready() {
        ensure!(began.elapsed() < PATIENCE, "no {what} came");
        thread::sleep(PAUSE);
    }
    Ok(())
}

/// Whether `process` was there to get the signal. `0` is none at all.
fn kill(signal: &str, process: &str) -> bool {
    let mut kill = Command::new("kill");
    let kill = kill.args(["-s", signal, process]).stderr(Stdio::null());
    kill.status().is_ok_and(|status| status.success())
}

#[test]
fn a_command_told_to_stop_ends_all_it_started_and_removes_its_folder() -> anyhow::Result<()> {
    // As cargo does with rustc, the script starts another program and waits for it.
    let mut desktop = Desktop::start("sleep 60 & echo $! > started; wait")?;
    let started = desktop.started()?;
    let copy = desktop.copy()?;

    desktop.stop()?;

    assert_eq!(desktop.code()?, Some(1));
    assert!(!copy.exists(), "{} is left", copy.display());
    wait_until("end of what cargo started", || !kill("0", &started))
}

#[test]
fn a_command_that_fails_removes_its_folder_too() -> anyhow::Result<()> {
    // It ends once the test has seen the copy.
    let mut desktop = Desktop::start("until [ -e seen ]; do sleep 0.01; done; exit 101")?;
    let copy = desktop.copy()?;

    fs::write(desktop.notes.path().join("seen"), "")?;

    assert_eq!(desktop.code()?, Some(1));
    assert!(!copy.exists(), "{} is left", copy.display());
    Ok(())
}
