//! The running app's side: one request line from each terminal that connects, handed to the core, and the core's
//! answer written back.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::commands::{self, Answer, CommandId, Commands};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::endpoint::Endpoint;
use crate::wire::{self, Reply};

/// How long a terminal may take to send its line once connected.
const READ_PATIENCE: Duration = Duration::from_secs(5);
/// How long the core may take to answer. Pairing over SSH runs SSH twice, each with its own time limit.
const ANSWER_PATIENCE: Duration = Duration::from_secs(150);

const TOO_LONG: &str = "Burrow took too long to answer.";
const QUITTING: &str = "Burrow is quitting.";

type Waiting = Arc<Mutex<HashMap<CommandId, oneshot::Sender<Reply>>>>;
type SharedSink = Arc<Mutex<Option<Sink<commands::Event>>>>;

/// The commands port: the app's end of the channel the `burrow` command talks to.
pub struct LocalCommands {
    endpoint: Endpoint,
    runtime: Handle,
    serving: Option<Serving>,
}

struct Serving {
    sink: SharedSink,
    waiting: Waiting,
    accept: JoinHandle<()>,
    #[cfg(unix)]
    socket: std::path::PathBuf,
}

impl LocalCommands {
    /// Takes commands at `endpoint`, on `runtime`, once started.
    pub fn new(endpoint: Endpoint, runtime: Handle) -> Self {
        Self {
            endpoint,
            runtime,
            serving: None,
        }
    }
}

impl Commands for LocalCommands {
    fn start(&mut self, sink: Sink<commands::Event>) -> Result<(), commands::Error> {
        self.stop();
        let sink: SharedSink = Arc::new(Mutex::new(Some(sink)));
        let waiting: Waiting = Arc::default();
        let _entered = self.runtime.enter();
        let listener = platform::listen(&self.endpoint)?;
        let accept = self.runtime.spawn(platform::accept(
            listener,
            self.endpoint.clone(),
            Asking {
                sink: Arc::clone(&sink),
                waiting: Arc::clone(&waiting),
                next: Arc::default(),
            },
        ));
        tracing::info!(endpoint = %self.endpoint, "taking commands");
        self.serving = Some(Serving {
            sink,
            waiting,
            accept,
            #[cfg(unix)]
            socket: self.endpoint.path().to_owned(),
        });
        Ok(())
    }

    fn answer(&mut self, command: CommandId, answer: Answer) {
        let Some(serving) = &self.serving else {
            return;
        };
        if let Some(waiting) = lock(&serving.waiting).remove(&command) {
            // The terminal may have left; then nobody hears it.
            let _ = waiting.send(Reply::to_answer(&answer));
        }
    }

    fn stop(&mut self) {
        let Some(serving) = self.serving.take() else {
            return;
        };
        *lock(&serving.sink) = None;
        serving.accept.abort();
        for (_, waiting) in lock(&serving.waiting).drain() {
            let _ = waiting.send(Reply::Refused(QUITTING.to_owned()));
        }
        #[cfg(unix)]
        {
            let _ = std::fs::remove_file(&serving.socket);
        }
    }
}

impl Drop for LocalCommands {
    fn drop(&mut self) {
        self.stop();
    }
}

/// What every connection shares: the core's sink while started, the terminals waiting and the next number.
#[derive(Clone)]
struct Asking {
    sink: SharedSink,
    waiting: Waiting,
    next: Arc<AtomicU64>,
}

/// One terminal: its line, the core's answer, written back. The connection closes after it.
async fn serve(mut stream: impl AsyncRead + AsyncWrite + Unpin, asking: Asking) {
    let reply = match tokio::time::timeout(READ_PATIENCE, read_line(&mut stream)).await {
        Ok(Some(line)) => match wire::read_request(&line) {
            Ok(asked) => ask(asked, &asking).await,
            Err(reply) => reply,
        },
        Ok(None) | Err(_) => return,
    };
    let _ = stream.write_all(reply.line().as_bytes()).await;
    let _ = stream.shutdown().await;
}

async fn ask(asked: commands::Command, asking: &Asking) -> Reply {
    let command = CommandId::new(asking.next.fetch_add(1, Ordering::Relaxed) + 1);
    let (answer, answered) = oneshot::channel();
    lock(&asking.waiting).insert(command, answer);
    {
        let sink = lock(&asking.sink);
        let Some(sink) = sink.as_ref() else {
            lock(&asking.waiting).remove(&command);
            return Reply::Refused(QUITTING.to_owned());
        };
        sink.send(commands::Event::Asked { command, asked });
    }
    match tokio::time::timeout(ANSWER_PATIENCE, answered).await {
        Ok(Ok(reply)) => reply,
        Ok(Err(_)) => Reply::Refused(QUITTING.to_owned()),
        Err(_) => {
            lock(&asking.waiting).remove(&command);
            Reply::Refused(TOO_LONG.to_owned())
        }
    }
}

/// One line, at most `MAX_LINE` bytes, without its newline; `None` when the terminal sent none.
pub(crate) async fn read_line(stream: impl AsyncRead + Unpin) -> Option<String> {
    let mut line = String::new();
    let read = BufReader::new(stream.take(wire::MAX_LINE as u64))
        .read_line(&mut line)
        .await
        .ok()?;
    (read > 0 && line.ends_with('\n')).then(|| line.trim_end().to_owned())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(endpoint: &Endpoint, error: &std::io::Error) -> commands::Error {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => {
            commands::Error::PermissionNeeded(endpoint.to_string())
        }
        std::io::ErrorKind::AddrInUse | std::io::ErrorKind::AlreadyExists => {
            commands::Error::Taken(endpoint.to_string())
        }
        _ => commands::Error::Failed(format!("{endpoint}: {error}")),
    }
}

#[cfg(unix)]
mod platform {
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::time::Duration;

    use burrow_app::port::commands;
    use tokio::net::UnixListener;

    use super::{Asking, failed, serve};
    use crate::endpoint::Endpoint;

    pub(super) fn listen(endpoint: &Endpoint) -> Result<UnixListener, commands::Error> {
        let path = endpoint.path();
        if let Some(folder) = path.parent()
            && !folder.exists()
        {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(folder)
                .map_err(|error| failed(endpoint, &error))?;
        }
        if path.exists() {
            // A socket left by a Burrow that ended without removing it answers nobody; one that answers is in use.
            if std::os::unix::net::UnixStream::connect(path).is_ok() {
                return Err(commands::Error::Taken(endpoint.to_string()));
            }
            fs::remove_file(path).map_err(|error| failed(endpoint, &error))?;
        }
        let listener = UnixListener::bind(path).map_err(|error| failed(endpoint, &error))?;
        // The folder lets only this user in already; the socket says so too.
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|error| failed(endpoint, &error))?;
        Ok(listener)
    }

    pub(super) async fn accept(listener: UnixListener, endpoint: Endpoint, asking: Asking) {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    tokio::spawn(serve(stream, asking.clone()));
                }
                Err(error) => {
                    tracing::warn!(%endpoint, %error, "a terminal could not connect");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::time::Duration;

    use burrow_app::port::commands;
    use tokio::net::windows::named_pipe::NamedPipeServer;

    use super::{Asking, failed, serve};
    use crate::endpoint::Endpoint;
    use crate::pipe_security;

    pub(super) fn listen(endpoint: &Endpoint) -> Result<NamedPipeServer, commands::Error> {
        pipe_security::create_pipe(endpoint.name(), true).map_err(|error| {
            // ERROR_ACCESS_DENIED for the first instance: another program holds the name.
            if error.raw_os_error() == Some(5) {
                commands::Error::Taken(endpoint.to_string())
            } else {
                failed(endpoint, &error)
            }
        })
    }

    pub(super) async fn accept(mut pipe: NamedPipeServer, endpoint: Endpoint, asking: Asking) {
        loop {
            if let Err(error) = pipe.connect().await {
                tracing::warn!(%endpoint, %error, "a terminal could not connect");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
            let next = loop {
                match pipe_security::create_pipe(endpoint.name(), false) {
                    Ok(next) => break next,
                    Err(error) => {
                        tracing::warn!(%endpoint, %error, "no pipe for the next terminal");
                        tokio::time::sleep(Duration::from_secs(1)).await;
                    }
                }
            };
            let connected = std::mem::replace(&mut pipe, next);
            tokio::spawn(serve(connected, asking.clone()));
        }
    }
}
