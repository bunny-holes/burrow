//! `cargo compare`: pictures of the app's parts beside the draft's, for the last comparison (`design/UI.md`). They stay in
//! `target/ui-compare` and are never committed.

use anyhow::bail;

use crate::job::Job;
use crate::shell::{Cmd, Machine};

/// The ignored test that draws every story of the Library, with no window.
const STORIES: [&str; 6] = [
    "-p",
    "burrow-ui",
    "--locked",
    "--run-ignored",
    "only",
    "story_pictures",
];

pub(crate) fn compare(job: &Job) -> anyhow::Result<()> {
    if !cfg!(target_os = "macos") {
        bail!("cargo compare runs only on macOS, where the app's pictures are drawn");
    }
    let here = Machine::ThisComputer;
    here.run(&job.cargo(&["nextest", "run"], &STORIES))?;
    // Playwright, which takes the draft's pictures, is run from Node.
    here.run(&Cmd::new(["node", "scripts/ui-compare.mjs"]))
}
