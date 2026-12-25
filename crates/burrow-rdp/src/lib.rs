//! The screen of another computer over Remote Desktop, and the certificate that this one's shows (#130), with
//! Devolutions' `IronRDP` for the protocol.
//!
//! An open screen is a thread of its own, because drawing what the other computer sends is work and the runtime also
//! carries the pointer. It connects and signs in (`connect`), then shows what is drawn there and puts in what the user
//! does (`session`), until either side ends it.

#![deny(unsafe_code)]

mod connect;
mod cores;
mod h264;
mod keys;
mod pace;
mod pipeline;
mod session;
mod shown;
mod tiles;
mod tls;

use std::fmt;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::remote_screen::{End, Event, Host, RemoteScreen, ScreenInput, SignIn};
use burrow_domain::ScreenSize;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::sync::oneshot;

pub use shown::RdpCertificate;

/// How long a screen that is closed may take over its last words, so that a connection that hangs keeps nobody.
const LAST_WORDS: Duration = Duration::from_secs(1);

/// Screens of other computers over Remote Desktop, one at a time.
pub struct RdpScreen {
    runtime: Handle,
    open: Option<Open>,
    /// The thread of the last screen, which ends soon after its `Open` is gone.
    thread: Option<JoinHandle<()>>,
}

/// What an open screen is told through. Dropping it closes the screen.
struct Open {
    commands: UnboundedSender<Command>,
    /// Beside the commands, for a screen that does not come to them any more.
    _closing: oneshot::Sender<()>,
}

/// What the port asks of an open screen.
#[derive(Debug)]
enum Command {
    PutIn(ScreenInput),
    Resize(ScreenSize),
}

impl RdpScreen {
    pub fn new(runtime: Handle) -> Self {
        Self {
            runtime,
            open: None,
            thread: None,
        }
    }

    fn tell(&self, command: Command) {
        if let Some(open) = &self.open {
            // The thread is gone once the screen ended, and then there is nothing to tell.
            let _ = open.commands.send(command);
        }
    }
}

impl RemoteScreen for RdpScreen {
    fn open(&mut self, host: Host, sign_in: SignIn, size: ScreenSize, sink: Sink<Event>) {
        self.close();
        let before = self.thread.take();
        let (commands, asked) = mpsc::unbounded_channel();
        let (closing, closed) = oneshot::channel();
        let runtime = self.runtime.clone();
        let told = sink.clone();
        let started = thread::Builder::new()
            .name("remote-screen".to_owned())
            .spawn(move || {
                if let Some(before) = before {
                    // Its last event comes before the first of this one.
                    let _ = before.join();
                }
                let end = runtime.block_on(async {
                    tokio::select! {
                        end = show(host, sign_in, size, asked, &told) => end,
                        () = given_up(closed) => End::Closed,
                    }
                });
                tracing::info!(address = %host.address, ?end, "the screen is not open any more");
                told.send(Event::Ended(end));
            });
        match started {
            Ok(thread) => {
                self.thread = Some(thread);
                self.open = Some(Open {
                    commands,
                    _closing: closing,
                });
            }
            Err(error) => sink.send(Event::Ended(failed("starting its thread", error))),
        }
    }

    fn put_in(&mut self, input: ScreenInput) {
        self.tell(Command::PutIn(input));
    }

    fn resize(&mut self, size: ScreenSize) {
        self.tell(Command::Resize(size));
    }

    fn close(&mut self) {
        self.open = None;
    }
}

/// The runtime outlives the thread that uses it.
impl Drop for RdpScreen {
    fn drop(&mut self) {
        self.close();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Opens the screen and shows it until it ends.
async fn show(
    host: Host,
    sign_in: SignIn,
    size: ScreenSize,
    mut commands: UnboundedReceiver<Command>,
    sink: &Sink<Event>,
) -> End {
    let mut wanted = size;
    let connected = tokio::select! {
        connected = connect::connect(host, sign_in, size) => connected,
        () = closed_before(&mut commands, &mut wanted) => Err(End::Closed),
    };
    let shown = match connected {
        Ok(connected) => {
            sink.send(Event::SignedIn);
            session::show(connected, size, wanted, &mut commands, sink).await
        }
        Err(end) => Err(end),
    };
    let Err(end) = shown;
    end
}

/// Ends when the screen is closed before it is there. What is put in until then is dropped; the last size is kept.
async fn closed_before(commands: &mut UnboundedReceiver<Command>, wanted: &mut ScreenSize) {
    while let Some(command) = commands.recv().await {
        if let Command::Resize(size) = command {
            *wanted = size;
        }
    }
}

async fn given_up(closed: oneshot::Receiver<()>) {
    // It is only ever dropped.
    let _ = closed.await;
    tokio::time::sleep(LAST_WORDS).await;
}

/// Something failed that the user can do nothing about but try again.
fn failed(what: &str, error: impl fmt::Display) -> End {
    End::Failed(format!("{what}: {error}"))
}
