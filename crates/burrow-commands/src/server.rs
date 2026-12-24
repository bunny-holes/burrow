//! The running app's side: one request line from each terminal that connects, handed to the core, and the core's
//! answer written back, after what a terminal that asked to pair over SSH is sent to do first (`terminals`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::commands::{self, Answer, CommandId, Commands};
use burrow_app::port::remote;
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio::time::{Instant, timeout, timeout_at};

use crate::endpoint::Endpoint;
use crate::terminals::{Errand, Terminals, Told};
use crate::wire::{self, CameBack, Reply, ToTerminal};

/// How long a terminal may take to send its line once connected.
const READ_PATIENCE: Duration = Duration::from_secs(5);
/// How long the core may take to answer. Pairing over SSH runs SSH twice, each with its own time limit.
const ANSWER_PATIENCE: Duration = Duration::from_secs(150);

const TOO_LONG: &str = "Burrow took too long to answer.";
const QUITTING: &str = "Burrow is quitting.";

type SharedSink = Arc<Mutex<Option<Sink<commands::Event>>>>;

/// The commands port: the app's end of the channel the `burrow` command talks to.
pub struct LocalCommands {
    endpoint: Endpoint,
    runtime: Handle,
    terminals: Terminals,
    /// Counts the commands.
    asked: Arc<AtomicU64>,
    serving: Option<Serving>,
}

struct Serving {
    sink: SharedSink,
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
            terminals: Terminals::default(),
            asked: Arc::default(),
            serving: None,
        }
    }

    /// The terminals that wait here, for `SshRemote::through`.
    pub fn terminals(&self) -> Terminals {
        self.terminals.clone()
    }
}

impl Commands for LocalCommands {
    fn start(&mut self, sink: Sink<commands::Event>) -> Result<(), commands::Error> {
        self.stop();
        let sink: SharedSink = Arc::new(Mutex::new(Some(sink)));
        let _entered = self.runtime.enter();
        let listener = platform::listen(&self.endpoint)?;
        let accept = self.runtime.spawn(platform::accept(
            listener,
            self.endpoint.clone(),
            Asking {
                sink: Arc::clone(&sink),
                terminals: self.terminals.clone(),
                asked: Arc::clone(&self.asked),
            },
        ));
        tracing::info!(endpoint = %self.endpoint, "taking commands");
        self.serving = Some(Serving {
            sink,
            accept,
            #[cfg(unix)]
            socket: self.endpoint.path().to_owned(),
        });
        Ok(())
    }

    fn answer(&mut self, command: CommandId, answer: Answer) {
        self.terminals.answer(command, Reply::to_answer(&answer));
    }

    fn stop(&mut self) {
        let Some(serving) = self.serving.take() else {
            return;
        };
        *lock(&serving.sink) = None;
        serving.accept.abort();
        self.terminals
            .answer_all(&Reply::Refused(QUITTING.to_owned()));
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

/// What every connection shares: the core's sink while started, the terminals waiting and how many commands there were.
#[derive(Clone)]
struct Asking {
    sink: SharedSink,
    terminals: Terminals,
    asked: Arc<AtomicU64>,
}

/// One terminal: its line, the core's answer, written back. The connection closes after it.
async fn serve(terminal: impl AsyncRead + AsyncWrite + Unpin, asking: Asking) {
    let mut terminal = BufReader::new(terminal);
    let reply = match timeout(READ_PATIENCE, read_line(&mut terminal)).await {
        Ok(Some(line)) => match wire::read_request(&line) {
            Ok(asked) => ask(asked, &asking, &mut terminal).await,
            Err(reply) => reply,
        },
        Ok(None) | Err(_) => return,
    };
    let _ = say(&mut terminal, &ToTerminal::Answer(reply).line()).await;
    let _ = terminal.shutdown().await;
}

/// Hands `asked` to the core and waits for its answer, sending the terminal on the errands that come before it.
async fn ask(
    asked: commands::Command,
    asking: &Asking,
    terminal: &mut (impl AsyncBufRead + AsyncWrite + Unpin),
) -> Reply {
    let command = CommandId::new(asking.asked.fetch_add(1, Ordering::Relaxed) + 1);
    let mut told = asking.terminals.wait(command, &asked);
    {
        let sink = lock(&asking.sink);
        let Some(sink) = sink.as_ref() else {
            asking.terminals.forget(command);
            return Reply::Refused(QUITTING.to_owned());
        };
        sink.send(commands::Event::Asked { command, asked });
    }
    let until = Instant::now() + ANSWER_PATIENCE;
    loop {
        match timeout_at(until, told.recv()).await {
            Ok(Some(Told::Answer(reply))) => return reply,
            Ok(Some(Told::Go(errand))) => {
                if timeout_at(until, go(terminal, errand)).await.is_err() {
                    asking.terminals.forget(command);
                    return Reply::Refused(TOO_LONG.to_owned());
                }
            }
            Ok(None) => return Reply::Refused(QUITTING.to_owned()),
            Err(_) => {
                asking.terminals.forget(command);
                return Reply::Refused(TOO_LONG.to_owned());
            }
        }
    }
}

/// Sends the terminal on `errand` and hears what came back. One that leaves meanwhile drops the errand, which says so.
async fn go(terminal: &mut (impl AsyncBufRead + AsyncWrite + Unpin), errand: Errand) {
    let line = ToTerminal::PassOn {
        line: errand.line().trim_end().to_owned(),
    }
    .line();
    if say(terminal, &line).await.is_err() {
        return;
    }
    let Some(said) = read_line(terminal).await else {
        return;
    };
    errand.came_back(CameBack::read(&said).map_or_else(
        || {
            Err(remote::Error::Failed(
                "the terminal said something else".to_owned(),
            ))
        },
        |came_back| came_back.answer,
    ));
}

async fn say(terminal: &mut (impl AsyncWrite + Unpin), line: &str) -> std::io::Result<()> {
    terminal.write_all(line.as_bytes()).await?;
    terminal.flush().await
}

/// One line, at most `MAX_LINE` bytes, without its newline; `None` when the terminal sent none.
async fn read_line(terminal: &mut (impl AsyncBufRead + Unpin)) -> Option<String> {
    let mut line = String::new();
    let read = terminal
        .take(wire::MAX_LINE as u64)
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
        pipe_security::create_pipe(endpoint, true).map_err(|error| {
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
                match pipe_security::create_pipe(&endpoint, false) {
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
