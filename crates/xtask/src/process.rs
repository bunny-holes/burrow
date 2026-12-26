//! The programs these commands start. When a command is told to stop, they are told too: by `jeopseon-tasks`, and on
//! Windows by the console. The command itself notes it here. It starts nothing more, waits for what runs and ends as if
//! that had failed, so nothing writes any more into the folder that is removed after them (`job`).

use std::io::{self, BufRead as _, BufReader};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use signal_hook::consts::{SIGINT, SIGTERM};

static TOLD_TO_STOP: AtomicBool = AtomicBool::new(false);

/// From now on Ctrl-C and `kill` do not end this command at once: it goes on to clean up.
pub(crate) fn listen() -> io::Result<()> {
    for signal in [SIGINT, SIGTERM] {
        signal_hook::flag::register(signal, &TOLD_TO_STOP)?;
    }
    Ok(())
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

/// Runs `command` to its end and gives what it wrote.
pub(crate) fn output(command: &mut Command) -> io::Result<Output> {
    let command = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let ended = start(command)?.wait_with_output();
    unless_stopped(ended)
}

/// It gets nothing from the terminal.
fn start(command: &mut Command) -> io::Result<Child> {
    unless_stopped(Ok(()))?;
    command.stdin(Stdio::null()).spawn()
}

/// `ended`, or that this command was told to stop meanwhile, even when the program ended well before it heard of that.
fn unless_stopped<T>(ended: io::Result<T>) -> io::Result<T> {
    if TOLD_TO_STOP.load(Ordering::SeqCst) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "told to stop"));
    }
    ended
}
