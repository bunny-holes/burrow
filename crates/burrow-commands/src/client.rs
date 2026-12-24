//! The terminal's side: `burrow key`, `burrow trust` and `burrow pair --ssh` ask the running app and print its answer;
//! `burrow relay` passes one line from SSH to it and its answer back. Blocking, as a terminal waits anyway.

use std::fmt;
use std::io::{self, BufRead, Read, Write};

use burrow_app::port::commands::Command;

use crate::endpoint::Endpoint;
use crate::ssh::{self, Runner};
use crate::wire::{self, CameBack, Reply, ToTerminal};
use crate::words;

/// Why the running app gave no answer.
#[derive(Debug)]
pub enum Unanswered {
    /// No Burrow runs for this user on this computer.
    NotRunning,
    /// Something answers at the endpoint that is not Burrow's: nothing was said to it.
    NotBurrow,
    Failed(String),
}

impl fmt::Display for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRunning => f.write_str(words::NOT_RUNNING),
            Self::NotBurrow => {
                f.write_str("Something else answers where Burrow should. Nothing was sent to it.")
            }
            Self::Failed(why) => write!(f, "Burrow could not be asked: {why}"),
        }
    }
}

/// Asks the running app and waits for its answer. One that asks to pair over SSH may run the user's `ssh` for the app on
/// the way, to the host the command names and no other.
pub fn ask(endpoint: &Endpoint, command: &Command, ssh: &dyn Runner) -> Result<Reply, Unanswered> {
    let mut burrow = Channel::open(endpoint)?;
    burrow.say(&wire::request_line(command))?;
    loop {
        match (ToTerminal::read(&burrow.hear()?), command) {
            (Some(ToTerminal::Answer(reply)), _) => return Ok(reply),
            (Some(ToTerminal::PassOn { line }), Command::PairOverSsh { host, .. }) => {
                let answer = ssh::exchange(ssh, host, &format!("{line}\n"));
                burrow.say(&CameBack { answer }.line())?;
            }
            (Some(ToTerminal::PassOn { .. }) | None, _) => {
                return Err(Unanswered::Failed("an answer it could not read".into()));
            }
        }
    }
}

/// Passes one request line from `input` to the running app and its answer to `output`, as `burrow relay` does at the
/// far end of SSH. When the app cannot be asked, the answer says why.
pub fn relay(endpoint: &Endpoint, input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut line = String::new();
    input.take(wire::MAX_LINE as u64).read_line(&mut line)?;
    let answer = if line.ends_with('\n') {
        match exchange(endpoint, &line) {
            Ok(answer) => format!("{answer}\n"),
            Err(Unanswered::NotRunning) => Reply::Absent(words::NOT_RUNNING.to_owned()).line(),
            Err(other) => Reply::Refused(other.to_string()).line(),
        }
    } else {
        Reply::Refused(words::NOT_UNDERSTOOD.to_owned()).line()
    };
    output.write_all(answer.as_bytes())?;
    output.flush()
}

/// Sends `line` and reads the one line answered, without its newline.
fn exchange(endpoint: &Endpoint, line: &str) -> Result<String, Unanswered> {
    let mut burrow = Channel::open(endpoint)?;
    burrow.say(line)?;
    burrow.hear()
}

/// The way to the running app, once it is known to be it.
struct Channel(io::BufReader<platform::Stream>);

impl Channel {
    fn open(endpoint: &Endpoint) -> Result<Self, Unanswered> {
        platform::connect(endpoint).map(|stream| Self(io::BufReader::new(stream)))
    }

    /// Says `line`, which has its newline.
    fn say(&mut self, line: &str) -> Result<(), Unanswered> {
        let stream = self.0.get_mut();
        stream
            .write_all(line.as_bytes())
            .and_then(|()| stream.flush())
            .map_err(|error| Unanswered::Failed(error.to_string()))
    }

    /// The next line, without its newline.
    fn hear(&mut self) -> Result<String, Unanswered> {
        let mut line = String::new();
        (&mut self.0)
            .take(wire::MAX_LINE as u64)
            .read_line(&mut line)
            .map_err(|error| Unanswered::Failed(error.to_string()))?;
        if line.is_empty() {
            return Err(Unanswered::Failed("it closed without answering".into()));
        }
        Ok(line.trim_end().to_owned())
    }
}

#[cfg(unix)]
mod platform {
    use std::io::ErrorKind;
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixStream;

    use super::Unanswered;
    use crate::endpoint::Endpoint;

    pub(super) type Stream = UnixStream;

    pub(super) fn connect(endpoint: &Endpoint) -> Result<Stream, Unanswered> {
        let path = endpoint.path();
        let socket = match std::fs::symlink_metadata(path) {
            Ok(socket) => socket,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Err(Unanswered::NotRunning);
            }
            Err(error) => return Err(Unanswered::Failed(error.to_string())),
        };
        // The data folder lets only this user in; a socket another user made there is not Burrow's.
        let folder_owner = path
            .parent()
            .and_then(|folder| std::fs::metadata(folder).ok())
            .map(|folder| folder.uid());
        if folder_owner != Some(socket.uid()) {
            return Err(Unanswered::NotBurrow);
        }
        UnixStream::connect(path).map_err(|error| match error.kind() {
            ErrorKind::NotFound | ErrorKind::ConnectionRefused => Unanswered::NotRunning,
            _ => Unanswered::Failed(error.to_string()),
        })
    }
}

#[cfg(windows)]
mod platform {
    use std::fs::{File, OpenOptions};
    use std::io::ErrorKind;
    use std::os::windows::fs::OpenOptionsExt;
    use std::thread;
    use std::time::Duration;

    use windows::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;

    use super::Unanswered;
    use crate::endpoint::Endpoint;
    use crate::pipe_security;

    /// `ERROR_PIPE_BUSY`: every instance is taken; the server makes another as soon as it takes one.
    const PIPE_BUSY: i32 = 231;

    pub(super) type Stream = File;

    pub(super) fn connect(endpoint: &Endpoint) -> Result<Stream, Unanswered> {
        for _ in 0..50 {
            let opened = OpenOptions::new()
                // To talk alone: what `write` asks for includes making an instance of the pipe, which only its owner may.
                .access_mode(pipe_security::TALK)
                // Whoever made the pipe learns who asks, and cannot act as them.
                .security_qos_flags(SECURITY_IDENTIFICATION.0)
                .open(endpoint.name());
            match opened {
                Ok(pipe) => {
                    return match pipe_security::made_by_burrow(&pipe, endpoint.served_by()) {
                        Ok(true) => Ok(pipe),
                        Ok(false) => Err(Unanswered::NotBurrow),
                        Err(error) => Err(Unanswered::Failed(error.to_string())),
                    };
                }
                Err(error) if error.raw_os_error() == Some(PIPE_BUSY) => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    return Err(Unanswered::NotRunning);
                }
                Err(error) => return Err(Unanswered::Failed(error.to_string())),
            }
        }
        Err(Unanswered::Failed("every connection to it is busy".into()))
    }
}
