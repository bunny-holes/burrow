//! `cargo verify`: the one check, on a Mac before each commit and on Linux in CI.

use crate::job::Job;
use crate::shell::{Cmd, Machine};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Options {
    /// Clippy and the tests of these crates only; of the whole workspace when there are none.
    pub(crate) crates: Vec<String>,
    /// Also the tests that need an OS or a network.
    pub(crate) all: bool,
}

/// Runs each check in turn and stops at the first that fails.
pub(crate) fn verify(job: &Job, options: &Options) -> anyhow::Result<()> {
    for check in checks(job, options) {
        eprintln!("$ {check}");
        Machine::ThisComputer.run(&check)?;
    }
    Ok(())
}

/// The quick ones first.
fn checks(job: &Job, options: &Options) -> Vec<Cmd> {
    let mut crates: Vec<&str> = options
        .crates
        .iter()
        .flat_map(|name| ["-p", name])
        .collect();
    if crates.is_empty() {
        crates.push("--workspace");
    }
    let with = |args: &[&'static str]| [&crates[..], &["--locked"], args].concat();
    let tests = ["nextest", "run"];
    let mut checks = vec![
        Cmd::new(["cargo", "fmt", "--all", "--check"]),
        Cmd::new(["cargo", "deny", "--locked", "check"]),
        job.cargo(
            &["clippy"],
            &with(&["--all-targets", "--", "-D", "warnings"]),
        ),
        job.cargo(&tests, &with(&[])),
    ];
    if options.all {
        // One at a time: some share the clipboard or the network of this computer.
        let alone = [
            "--run-ignored",
            "only",
            "--test-threads",
            "1",
            "--no-tests",
            "pass",
        ];
        checks.push(job.cargo(&tests, &with(&alone)));
    }
    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The checks as they read, building in a folder that is kept.
    fn lines(options: &Options) -> anyhow::Result<Vec<String>> {
        let jobs = tempfile::tempdir()?;
        let job = Job::begin_in(jobs.path(), Some("kept".into()))?;
        Ok(checks(&job, options)
            .iter()
            .map(ToString::to_string)
            .collect())
    }

    #[test]
    fn the_whole_workspace_is_checked_the_quick_ones_first() -> anyhow::Result<()> {
        assert_eq!(
            lines(&Options::default())?,
            [
                "cargo fmt --all --check",
                "cargo deny --locked check",
                "cargo clippy --target-dir kept --workspace --locked --all-targets -- -D warnings",
                "cargo nextest run --target-dir kept --workspace --locked",
            ]
        );
        Ok(())
    }

    #[test]
    fn crates_and_the_tests_that_need_an_os_are_asked_for() -> anyhow::Result<()> {
        let options = Options {
            crates: vec!["burrow-net".to_owned(), "burrow".to_owned()],
            all: true,
        };
        assert_eq!(
            lines(&options)?[2..],
            [
                "cargo clippy --target-dir kept -p burrow-net -p burrow --locked --all-targets -- -D warnings",
                "cargo nextest run --target-dir kept -p burrow-net -p burrow --locked",
                "cargo nextest run --target-dir kept -p burrow-net -p burrow --locked --run-ignored only \
                 --test-threads 1 --no-tests pass",
            ]
        );
        Ok(())
    }
}
