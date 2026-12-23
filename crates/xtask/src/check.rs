//! `cargo xtask check` runs on a Mac before each commit and on Linux in CI.

use std::iter;

use crate::shell::{Cmd, Machine};

const CHECKS: [&[&str]; 4] = [
    &["fmt", "--all", "--check"],
    &[
        "clippy",
        "--workspace",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
    ],
    &["nextest", "run", "--workspace", "--locked"],
    &["deny", "--locked", "check"],
];

/// Runs each check in turn and stops at the first that fails.
pub(crate) fn check() -> anyhow::Result<()> {
    for args in CHECKS {
        let cmd = Cmd::new(iter::once("cargo").chain(args.iter().copied()));
        eprintln!("$ {cmd}");
        Machine::ThisMac.run(&cmd)?;
    }
    Ok(())
}
