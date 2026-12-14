//! The terminal's side: `burrow key`, `burrow trust` and `burrow pair --ssh` ask the running app and print its answer;
//! `burrow relay` passes one line from SSH to it and its answer back. Blocking, as a terminal waits anyway.

use std::fmt;
use std::io::{self, BufRead, Read, Write};

use burrow_app::port::commands::Command;

use crate::endpoint::Endpoint;
use crate::wire::{self, Reply};
use crate::words;

/// Why the running app gave no answer.
#[derive(Debug)]
pub enum Unanswered {
    /// No Burrow runs for this user on this computer.
    NotRunning,
    /// Something answers at the endpoint that this user did not start: nothing was said to it.
    NotThisUser,
    Failed(String),
}

impl fmt::Display for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRunning => f.write_str(words::NOT_RUNNING),
            Self::NotThisUser => f.write_str(
                "Something that this user did not start answers where Burrow should. Nothing was sent to it.",
            ),
            Self::Failed(why) => write!(f, "Burrow could not be asked: {why}"),
        }
    }
}

/// Asks the running app and waits for its answer.
pub fn ask(endpoint: &Endpoint, command: &Command) -> Result<Reply, Unanswered> {
    let line = exchange(endpoint, &wire::request_line(command))?;
    Reply::read(&line).ok_or_else(|| Unanswered::Failed("an answer it could not read".into()))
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
    let mut stream = platform::connect(endpoint)?;
    stream
        .write_all(line.as_bytes())
        .and_then(|()| stream.flush())
        .map_err(|error| Unanswered::Failed(error.to_string()))?;
    let mut answer = String::new();
    io::BufReader::new(stream.take(wire::MAX_LINE as u64))
        .read_line(&mut answer)
        .map_err(|error| Unanswered::Failed(error.to_string()))?;
    if answer.is_empty() {
        return Err(Unanswered::Failed("it closed without answering".into()));
    }
    Ok(answer.trim_end().to_owned())
}

#[cfg(unix)]
mod platform {
    use std::io::ErrorKind;
    use std::os::unix::fs::MetadataExt;
    use std::os::unix::net::UnixStream;

    use super::Unanswered;
    use crate::endpoint::Endpoint;

    pub(super) fn connect(endpoint: &Endpoint) -> Result<UnixStream, Unanswered> {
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
            return Err(Unanswered::NotThisUser);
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
    use std::thread;
    use std::time::Duration;

    use super::Unanswered;
    use crate::endpoint::Endpoint;
    use crate::pipe_security;

    /// `ERROR_PIPE_BUSY`: every instance is taken; the server makes another as soon as it takes one.
    const PIPE_BUSY: i32 = 231;

    pub(super) fn connect(endpoint: &Endpoint) -> Result<File, Unanswered> {
        for _ in 0..50 {
            match OpenOptions::new()
                .read(true)
                .write(true)
                .open(endpoint.name())
            {
                Ok(pipe) => {
                    return match pipe_security::made_by_this_user(&pipe) {
                        Ok(true) => Ok(pipe),
                        Ok(false) => Err(Unanswered::NotThisUser),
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
