//! Whether this burrow runs as the macOS app, from inside `Burrow.app`, or bare, as `target/debug/burrow` does.

use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// True only on macOS, for an executable at `<name>.app/Contents/MacOS/<file>`.
pub(crate) fn running_inside() -> bool {
    path().is_some()
}

/// Capture the location before replacing the bundle, while the running program is still inside it.
pub(crate) fn path() -> Option<PathBuf> {
    let executable = env::current_exe().ok()?;
    if !cfg!(target_os = "macos") || !in_app_bundle(&executable) {
        return None;
    }
    executable.ancestors().nth(3).map(Path::to_owned)
}

fn in_app_bundle(executable: &Path) -> bool {
    let mut folders = executable.ancestors().skip(1);
    let (Some(macos), Some(contents), Some(app)) = (folders.next(), folders.next(), folders.next())
    else {
        return false;
    };
    macos.file_name() == Some(OsStr::new("MacOS"))
        && contents.file_name() == Some(OsStr::new("Contents"))
        && app.extension() == Some(OsStr::new("app"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::in_app_bundle;

    #[test]
    fn the_installed_app_is_in_a_bundle() {
        assert!(in_app_bundle(Path::new(
            "/Applications/Burrow.app/Contents/MacOS/burrow"
        )));
    }

    #[test]
    fn a_bare_build_is_not() {
        assert!(!in_app_bundle(Path::new("/src/burrow/target/debug/burrow")));
        assert!(!in_app_bundle(Path::new(
            "/src/burrow/target/debug/deps/burrow-0a1b2c"
        )));
        assert!(!in_app_bundle(Path::new("/tmp/Contents/MacOS/burrow")));
        assert!(!in_app_bundle(Path::new("burrow")));
    }
}
