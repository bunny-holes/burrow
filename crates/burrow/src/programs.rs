//! An installed Burrow on Windows is one program twice (`burrow-service`): `burrow.exe`, which opens windows, and
//! `burrow.com`, which a terminal finds first, waits for and hears.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, io};

/// The program that opens windows: this one, or the one beside it when this is the terminal's.
pub(crate) fn for_the_window() -> io::Result<PathBuf> {
    let this = env::current_exe()?;
    Ok(beside_the_terminals(&this).unwrap_or(this))
}

/// In the terminal's program, opens the other in its place and returns true. The terminal goes on, and closing it leaves
/// the window.
pub(crate) fn open_the_window_from_a_terminal() -> io::Result<bool> {
    let Some(program) = beside_the_terminals(&env::current_exe()?) else {
        return Ok(false);
    };
    Command::new(program)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(true)
}

/// The window's program beside `program`, when that is the terminal's.
fn beside_the_terminals(program: &Path) -> Option<PathBuf> {
    program
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("com"))
        .then(|| program.with_extension("exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_terminals_program_has_the_windows_one_beside_it() {
        let beside = |program: &str| beside_the_terminals(Path::new(program));

        assert_eq!(
            beside("Burrow/burrow.com"),
            Some(PathBuf::from("Burrow/burrow.exe"))
        );
        assert_eq!(
            beside("Burrow/BURROW.COM"),
            Some(PathBuf::from("Burrow/BURROW.exe"))
        );
        assert_eq!(beside("Burrow/burrow.exe"), None);
        assert_eq!(beside("Burrow.app/Contents/MacOS/burrow"), None);
    }
}
