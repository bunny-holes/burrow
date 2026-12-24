//! How a command ends: whatever happens, nothing it started goes on, and the folder it worked in is removed. A script
//! named `cargo` stands in for the real one.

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

/// As cargo does with rustc, it starts another program and waits for it.
const GOES_ON: &str = "sleep 60 & echo $! > started; wait";

/// `cargo xtask <word>` under way.
struct Task {
    command: Child,
    /// Where the script leaves its notes.
    notes: TempDir,
}

impl Task {
    /// The script answers `cargo metadata` as cargo does, does `at_work` for `cargo <verb>`, and nothing for the rest.
    /// For a build it first says that a program is there, as cargo does.
    fn start(word: &str, verb: &str, at_work: &str) -> anyhow::Result<Self> {
        let notes = tempfile::tempdir()?;
        let script = format!(
            r#"#!/bin/sh
[ "$1" = metadata ] && exec "{cargo}" "$@"
[ "$1" = {verb} ] || exit 0
cd "$(dirname "$0")"
if [ "$1" = build ]; then
    echo half > {program}
    echo "{{\"reason\":\"compiler-artifact\",\"executable\":\"$PWD/{program}\"}}"
fi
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
            .arg(word)
            .env("PATH", format!("{}:{path}", notes.path().display()))
            // What it sweeps is not what the tests are built in.
            .env("CARGO_TARGET_DIR", notes.path().join("target"))
            // So that a Mac's keychain is not asked.
            .env("BURROW_SIGN_IDENTITY", "nobody")
            .spawn()?;
        Ok(Self { command, notes })
    }

    /// The process the script started, once it did.
    fn started(&self) -> anyhow::Result<Pid> {
        let note = self.notes.path().join("started");
        wait_until("process of the script", || {
            fs::read_to_string(&note).is_ok_and(|text| text.ends_with('\n'))
        })?;
        let started = fs::read_to_string(note)?.trim().parse()?;
        Pid::from_raw(started).context("a process has a number")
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
        Ok(kill_process(Pid::from_child(&self.command), Signal::TERM)?)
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

fn wait_for_the_end_of(process: Pid) -> anyhow::Result<()> {
    wait_until("end of what cargo started", || {
        test_kill_process(process).is_err()
    })
}

/// What a shell says of a program that this signal ended.
const TERMINATED: Option<i32> = Some(128 + 15);

#[test]
fn a_shared_word_told_to_stop_ends_all_it_started() -> anyhow::Result<()> {
    let mut verify = Task::start("verify", "clippy", GOES_ON)?;
    let started = verify.started()?;

    verify.stop()?;

    assert_eq!(verify.code()?, TERMINATED);
    wait_for_the_end_of(started)
}

#[test]
fn an_own_word_told_to_stop_ends_all_it_started_and_removes_its_folder() -> anyhow::Result<()> {
    let mut desktop = Task::start("desktop", "build", GOES_ON)?;
    let started = desktop.started()?;
    let copy = desktop.copy()?;

    desktop.stop()?;

    assert_eq!(desktop.code()?, TERMINATED);
    assert!(!copy.exists(), "{} is left", copy.display());
    wait_for_the_end_of(started)
}

#[test]
fn a_command_that_fails_removes_its_folder_too() -> anyhow::Result<()> {
    // It ends once the test has seen the copy.
    let mut desktop = Task::start(
        "desktop",
        "build",
        "until [ -e seen ]; do sleep 0.01; done; exit 101",
    )?;
    let copy = desktop.copy()?;

    fs::write(desktop.notes.path().join("seen"), "")?;

    assert_eq!(desktop.code()?, Some(1));
    assert!(!copy.exists(), "{} is left", copy.display());
    Ok(())
}
