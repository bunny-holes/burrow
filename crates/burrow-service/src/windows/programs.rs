//! Burrow's programs on this computer: one folder under Program Files, which only the administrators may change, so the
//! service never runs a program another user could replace.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs, io, process};

use super::Error;
use crate::terminal_program::for_a_terminal;

const FOLDER: &str = "Burrow";
/// The program the service runs and the one that opens the desk.
const PROGRAM: &str = "burrow.exe";
/// The same one for a terminal, which finds it first: `.com` comes before `.exe` in `PATHEXT`.
const TERMINAL_PROGRAM: &str = "burrow.com";

pub(super) fn folder() -> Result<PathBuf, Error> {
    env::var_os("ProgramFiles")
        .map(|folder| PathBuf::from(folder).join(FOLDER))
        .ok_or_else(|| Error::Failed("ProgramFiles is not set".into()))
}

/// The program the service runs.
pub(super) fn program() -> Result<PathBuf, Error> {
    Ok(folder()?.join(PROGRAM))
}

/// Copies the program `from` under Program Files, and beside it the one for a terminal.
pub(super) fn place(from: &Path) -> Result<PathBuf, Error> {
    let folder = folder()?;
    fs::create_dir_all(&folder)
        .map_err(|error| Error::failed("the program's folder could not be made", error))?;
    let program = folder.join(PROGRAM);
    let terminal_program = folder.join(TERMINAL_PROGRAM);
    let copied = || {
        let bytes = fs::read(from)?;
        put(&program, &bytes)?;
        match for_a_terminal(&bytes) {
            Some(bytes) => put(&terminal_program, &bytes),
            None => Err(io::Error::other("it is not a window program")),
        }
    };
    copied().map_err(|error| {
        Error::failed("the program could not be copied under Program Files", error)
    })?;
    Ok(program)
}

/// Takes both programs off this computer, and the folder with them.
pub(super) fn remove() -> Result<(), Error> {
    let folder = folder()?;
    for name in [PROGRAM, TERMINAL_PROGRAM] {
        let program = folder.join(name);
        for path in [set_aside(&program), program] {
            if let Err(error) = take_away(&path) {
                tracing::warn!(%error, program = %path.display(), "the program stays");
            }
        }
    }
    let _ = fs::remove_dir(&folder);
    Ok(())
}

/// Puts `bytes` at `path`. Nobody can write to a program that runs, such as the window's or this one, but Windows lets
/// it be renamed, so it makes room for the new one.
fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|there| there == bytes) {
        return Ok(());
    }
    let set_aside = set_aside(path);
    let _ = fs::remove_file(&set_aside);
    fs::write(path, bytes).or_else(|_| {
        fs::rename(path, &set_aside)?;
        fs::write(path, bytes)
    })
}

/// The name of a program that made room for a new one while it ran. The next installation removes it.
fn set_aside(path: &Path) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(".old");
    PathBuf::from(name)
}

/// Removes the file at `path`. A program that runs, as this one does when a terminal takes Burrow off, cannot be
/// removed but can be moved: it goes to the folder for what is not kept.
fn take_away(path: &Path) -> io::Result<()> {
    let Err(error) = fs::remove_file(path) else {
        return Ok(());
    };
    if error.kind() == io::ErrorKind::NotFound {
        return Ok(());
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let elsewhere = env::temp_dir().join(format!("burrow-{}-{name}", process::id()));
    fs::rename(path, elsewhere)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This test's own program, which Windows keeps open while it runs.
    #[test]
    fn a_program_that_runs_makes_room_and_goes() {
        let folder = env::temp_dir().join(format!("burrow-programs-{}", process::id()));
        fs::create_dir_all(&folder).expect("a folder of the test's own");
        let program = folder.join("asleep.exe");
        fs::copy(r"C:\Windows\System32\PING.EXE", &program).expect("a small program to run");
        let mut running = process::Command::new(&program)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(process::Stdio::null())
            .spawn()
            .expect("it runs");

        assert!(fs::write(&program, b"new").is_err(), "it is held open");
        let put = put(&program, b"new");
        let there = fs::read(&program);
        let taken = take_away(&set_aside(&program));
        let gone = !set_aside(&program).exists();

        let _ = running.kill();
        let _ = running.wait();
        let _ = fs::remove_file(
            env::temp_dir().join(format!("burrow-{}-asleep.exe.old", process::id())),
        );
        let _ = fs::remove_dir_all(&folder);
        assert!(put.is_ok(), "{put:?}");
        assert_eq!(there.expect("the new one is there"), b"new");
        assert!(taken.is_ok(), "{taken:?}");
        assert!(gone);
    }
}
