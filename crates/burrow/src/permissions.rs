//! macOS gives Accessibility and Input Monitoring to the app that asks, known by its bundle id and the team that signed
//! it. Only the signed Burrow.app that `cargo xtask mac --install` installs keeps them from one build to the next.

use std::env;
use std::io::{self, Write as _};

use crate::app_bundle;

/// `burrow --check-permissions`: a line for each permission, on stdout. `cargo xtask mac --install` opens Burrow with
/// it through `open`, so that macOS answers for Burrow and not for the terminal or ssh that started it.
pub(crate) fn print() -> anyhow::Result<()> {
    let mut out = io::stdout().lock();
    for line in burrow_input::permissions_report() {
        writeln!(out, "{line}")?;
    }
    Ok(())
}

/// Says at start when this burrow is not inside an app bundle, as `target/debug/burrow` is not: macOS would give the
/// permissions to that one file, and the next build would lose them. It still starts, so tests and `cargo xtask dev`
/// without the team's Developer ID work.
pub(crate) fn warn_outside_the_app() {
    if app_bundle::running_inside() {
        return;
    }
    let executable = env::current_exe().map_or_else(
        |_| String::new(),
        |executable| executable.display().to_string(),
    );
    tracing::warn!(
        %executable,
        "this burrow is not inside Burrow.app: macOS would give the mouse and keyboard permissions to this file \
         alone, and a new build loses them. Try a build on a Mac with `cargo xtask mac --install`, which installs the \
         one signed Burrow.app"
    );
}
