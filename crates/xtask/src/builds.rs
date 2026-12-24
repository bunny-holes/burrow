//! Building Burrow itself. What cargo builds stays in `target` for the next command, and goes once no command uses it
//! any more (`jeopseon-tasks`).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context as _, ensure};
use jeopseon_tasks::{Builds, with_messages};
use serde_json::Value;

use crate::job::Job;
use crate::process;

/// What `target` may hold of builds before the command that has not run for longest loses its own. The checks and the
/// app of a day use half of it.
pub(crate) const LIMIT: u64 = 12 << 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Profile {
    Debug,
    Release,
}

/// Builds the program `burrow` and gives a copy of it in the folder of `job`.
///
/// It has the features people get it with, and not those of the tests. So GPUI, gpui-base, saseon and what uses them
/// are built once for the tests and once for the app, 0.6 GB. The tests' `test-support` is not for an app that is tried
/// on a real computer: in a debug build GPUI then keeps every frame on the screen readable, which costs its
/// presentation, and gpui-base and saseon write down every control and every text of each frame. The other reason is
/// rustls: the server the tests of Remote Desktop connect to turns on its `logging`, which the app does without.
///
/// The tests build a `burrow` too, for those that start it, and cargo puts both in the same place. The copy is
/// therefore made when cargo says the program is there, while no other cargo can be building.
pub(crate) fn burrow(job: &Job, profile: Profile) -> anyhow::Result<PathBuf> {
    let mut words = vec!["build", "--locked", "-p", "burrow"];
    if profile == Profile::Release {
        words.push("--release");
    }
    let builds = Builds::of(".")?.limit(LIMIT);
    let mut run = builds.run(&words);
    let command = format!("cargo {}", words.join(" "));
    eprintln!("$ {command}");
    let mut copy = None;
    let mut cargo = Command::new("cargo");
    // As `jeopseon-tasks` runs it: with this set, cargo would build everything a second time.
    cargo.env_remove("CARGO_INCREMENTAL");
    let status = process::lines(cargo.args(with_messages(&words)), |line| {
        run.read(&line);
        if let Some(program) = program_in(&line) {
            let name = program.file_name().unwrap_or_default();
            let place = job.folder().join(name);
            fs::copy(&program, &place)?;
            copy = Some(place);
        }
        Ok(())
    })
    .with_context(|| format!("cannot run {command}"))?;
    ensure!(status.success(), "`{command}` failed ({status})");
    let swept = run.sweep()?;
    eprintln!("{swept}");
    for twice in &swept.twice {
        eprintln!("  {twice}");
    }
    copy.with_context(|| format!("`{command}` named no program"))
}

/// The program that one of cargo's messages says is built. Nothing for a library, a build script or any other line.
fn program_in(line: &[u8]) -> Option<PathBuf> {
    let message: Value = serde_json::from_slice(line).ok()?;
    message["executable"].as_str().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_the_one_cargo_names() {
        let artifact = |executable: &str| {
            format!(r#"{{"reason":"compiler-artifact","filenames":[],"executable":{executable}}}"#)
        };
        assert_eq!(
            program_in(artifact(r#""/src/target/debug/burrow""#).as_bytes()),
            Some("/src/target/debug/burrow".into())
        );
        assert_eq!(program_in(artifact("null").as_bytes()), None);
        assert_eq!(
            program_in(br#"{"reason":"build-finished","success":true}"#),
            None
        );
        assert_eq!(program_in(b"a line of something else"), None);
    }
}
