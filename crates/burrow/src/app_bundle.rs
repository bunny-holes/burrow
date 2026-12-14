//! Whether this burrow runs as the macOS app, from inside `Burrow.app`, or bare, as `target/debug/burrow` does.

use std::env;
use std::ffi::OsStr;
use std::path::Path;

/// True only on macOS, for an executable at `<name>.app/Contents/MacOS/<file>`.
pub(crate) fn running_inside() -> bool {
    cfg!(target_os = "macos")
        && env::current_exe().is_ok_and(|executable| in_app_bundle(&executable))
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
