//! The programs these commands start, and ending them when a command is told to stop.
//!
//! Each runs in a process group of its own and gets nothing from the terminal. A signal ends the whole group, cargo with
//! every rustc and test it started, so nothing writes any more into the folder that is removed after them (`job`).

use std::env;
use std::ffi::OsStr;
use std::io::{self, BufRead as _, BufReader};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) use group::{is_again, listen};

/// The number of the signal that told this command to stop; 0 until one does.
static STOPPED_BY: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn stopped_by() -> Option<usize> {
    match STOPPED_BY.load(Ordering::SeqCst) {
        0 => None,
        signal => Some(signal),
    }
}

/// Runs `command` to its end. What it writes goes where `command` says.
pub(crate) fn status(command: &mut Command) -> io::Result<ExitStatus> {
    let ended = start(command)?.wait();
    unless_stopped(ended)
}

/// Runs `command` to its end and gives `take` each line it writes to stdout, as soon as it is there.
pub(crate) fn lines(
    command: &mut Command,
    mut take: impl FnMut(Vec<u8>) -> io::Result<()>,
) -> io::Result<ExitStatus> {
    let mut child = start(command.stdout(Stdio::piped()))?;
    let written = child.stdout.take().expect("stdout is piped");
    let taken = BufReader::new(written)
        .split(b'\n')
        .try_for_each(|line| take(line?));
    let ended = child.wait();
    unless_stopped(taken.and(ended))
}

/// This program once more, for the words that come from `jeopseon-tasks`. They start cargo themselves, so a signal ends
/// that only when they run as a program like any other.
pub(crate) fn again<S: AsRef<OsStr>>(words: impl IntoIterator<Item = S>) -> io::Result<Command> {
    let mut again = Command::new(env::current_exe()?);
    group::name_again(&mut again);
    again.args(words);
    Ok(again)
}

/// Runs `command` to its end and gives what it wrote.
pub(crate) fn output(command: &mut Command) -> io::Result<Output> {
    let command = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let ended = start(command)?.wait_with_output();
    unless_stopped(ended)
}

fn start(command: &mut Command) -> io::Result<Child> {
    group::spawn(command.stdin(Stdio::null()))
}

/// `ended`, or that this command was told to stop meanwhile, even when the program ended well before it heard of that.
fn unless_stopped<T>(ended: io::Result<T>) -> io::Result<T> {
    group::ended();
    if stopped_by().is_some() {
        return Err(stopped());
    }
    ended
}

fn stopped() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "told to stop")
}

/// The group of the program that runs now.
#[cfg(unix)]
mod group {
    use std::env;
    use std::io;
    use std::os::unix::process::CommandExt as _;
    use std::process::{Child, Command};
    use std::sync::atomic::Ordering;
    use std::sync::{Mutex, MutexGuard, PoisonError};
    use std::thread;

    use rustix::process::{Pid, Signal, kill_process_group};
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    use signal_hook::iterator::Signals;

    use super::{STOPPED_BY, stopped, stopped_by};

    /// What `again` calls this program. Not a variable, which every program started below would have too.
    const AGAIN: &str = "xtask-in-a-group";

    static RUNNING: Mutex<Option<Pid>> = Mutex::new(None);

    pub(super) fn name_again(command: &mut Command) {
        command.arg0(AGAIN);
    }

    /// Whether this is the program `again` names, which is in a group already.
    pub(crate) fn is_again() -> bool {
        env::args_os().next().is_some_and(|name| name == AGAIN)
    }

    fn running() -> MutexGuard<'static, Option<Pid>> {
        RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// From now on Ctrl-C, a closed terminal and `kill` end what runs, and this command goes on to clean up and end.
    pub(crate) fn listen() -> io::Result<()> {
        let mut signals = Signals::new([SIGHUP, SIGINT, SIGTERM])?;
        thread::spawn(move || {
            for signal in &mut signals {
                // The first asks. A second comes from somebody who does not wait.
                let first = STOPPED_BY.swap(signal as usize, Ordering::SeqCst) == 0;
                if let Some(group) = *running() {
                    let how = if first { Signal::TERM } else { Signal::KILL };
                    // It fails only when the group has ended already.
                    let _ = kill_process_group(group, how);
                }
            }
        });
        Ok(())
    }

    /// Under the lock, so a signal either finds the group or keeps it from starting.
    pub(super) fn spawn(command: &mut Command) -> io::Result<Child> {
        let mut running = running();
        if stopped_by().is_some() {
            return Err(stopped());
        }
        let child = command.process_group(0).spawn()?;
        *running = Some(Pid::from_child(&child));
        Ok(child)
    }

    pub(super) fn ended() {
        *running() = None;
    }
}

/// The console tells every program in it of Ctrl-C itself. This one only has to stay, to clean up after them.
#[cfg(windows)]
mod group {
    use std::io;
    use std::process::{Child, Command};

    use signal_hook::consts::{SIGINT, SIGTERM};

    use super::{STOPPED_BY, stopped, stopped_by};

    pub(super) fn name_again(_: &mut Command) {}

    /// There are no groups here, so nothing is gained by running once more.
    pub(crate) fn is_again() -> bool {
        true
    }

    pub(crate) fn listen() -> io::Result<()> {
        for signal in [SIGINT, SIGTERM] {
            signal_hook::flag::register_usize(signal, &STOPPED_BY, signal as usize)?;
        }
        Ok(())
    }

    pub(super) fn spawn(command: &mut Command) -> io::Result<Child> {
        if stopped_by().is_some() {
            return Err(stopped());
        }
        command.spawn()
    }

    pub(super) fn ended() {}
}
