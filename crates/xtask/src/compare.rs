//! `cargo xtask compare`: pictures of the app's parts beside the draft's, for the last comparison (`design/UI.md`).
//! They stay in `target/ui-compare` and are never committed.

use anyhow::{Context as _, bail};
use jeopseon_tasks::Tasks;

use crate::shell::{Cmd, Machine};

/// The ignored test that draws every story of the Library, with no window.
const STORIES: [&str; 5] = ["-p", "burrow-ui", "--", "--ignored", "story_pictures"];

pub(crate) fn compare(tasks: &Tasks) -> anyhow::Result<()> {
    if !cfg!(target_os = "macos") {
        bail!("cargo xtask compare runs only on macOS, where the app's pictures are drawn");
    }
    tasks.test(&STORIES).context("cannot draw the stories")?;
    // Playwright, which takes the draft's pictures, is run from Node.
    Machine::ThisComputer.run(&Cmd::new(["node", "scripts/ui-compare.mjs"]))
}
