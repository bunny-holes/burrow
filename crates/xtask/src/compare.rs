//! `cargo xtask compare`: pictures of the app's parts beside the draft's, for the last comparison (`design/UI.md`).
//! They stay in `target/ui-compare` and are never committed.

use anyhow::{Context as _, bail, ensure};

use crate::process;
use crate::shell::{Cmd, Machine};

/// The ignored test that draws every story of the Library, with no window.
const STORIES: [&str; 6] = [
    "test",
    "-p",
    "burrow-ui",
    "--",
    "--ignored",
    "story_pictures",
];

pub(crate) fn compare() -> anyhow::Result<()> {
    if !cfg!(target_os = "macos") {
        bail!("cargo xtask compare runs only on macOS, where the app's pictures are drawn");
    }
    let drawn = process::again(STORIES).and_then(|mut test| process::status(&mut test));
    ensure!(
        drawn.context("cannot draw the stories")?.success(),
        "the stories could not be drawn"
    );
    // Playwright, which takes the draft's pictures, is run from Node.
    Machine::ThisComputer.run(&Cmd::new(["node", "scripts/ui-compare.mjs"]))
}
