//! `cargo xtask check`: the one check. A change is done when it passes; a Mac runs it before each commit. CI, switched
//! off while development comes first, runs it and nothing else on Windows and Linux.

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
