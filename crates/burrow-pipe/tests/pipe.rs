//! The core and its window in two ends of a pipe, with the real core loop and every other port faked. The named pipe
//! is Windows' alone; here windows come through in-memory streams, and the core admits or refuses them as told.

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use burrow_app::{Msg, Outbox, Ports, Sharing, State, mailbox, run};
use burrow_pipe::{Error, Listen, Refusal, WindowEnd, greet, serve};
use burrow_testkit::build::{computer_with_fingerprint, fingerprint};
use burrow_testkit::{
    FakeClipboard, FakeInputCapture, FakeInputEmulation, ManualClock, MemoryFolder,
    RecordingNotifier, RecordingPresenter, Wire, fake_discovery,
};
use tokio::io::DuplexStream;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::mpsc as async_mpsc;

/// Long enough for any machine; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);

/// Windows come through `incoming`; each is admitted, or refused with what `refusing` holds.
struct Streams {
    incoming: async_mpsc::UnboundedReceiver<DuplexStream>,
    refusing: Arc<Mutex<Option<Refusal>>>,
    hung_up: Arc<AtomicUsize>,
}

impl Listen for Streams {
    type Window = DuplexStream;

    async fn accept(&mut self) -> io::Result<DuplexStream> {
        self.incoming
            .recv()
            .await
            .ok_or_else(|| io::Error::other("no more windows"))
    }

    fn admit(&self, _window: &DuplexStream) -> Result<(), Refusal> {
        match *self.refusing.lock().expect("not poisoned") {
            Some(refusal) => Err(refusal),
            None => Ok(()),
        }
    }

    fn hang_up(&mut self, _window: DuplexStream) {
        self.hung_up.fetch_add(1, Ordering::SeqCst);
    }
}

/// A core whose window end is a pipe.
struct Core {
    runtime: Runtime,
    windows: async_mpsc::UnboundedSender<DuplexStream>,
    refusing: Arc<Mutex<Option<Refusal>>>,
    hung_up: Arc<AtomicUsize>,
    outbox: Outbox,
    thread: JoinHandle<()>,
}

fn start_core() -> Core {
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime starts");
    let (windows, incoming) = async_mpsc::unbounded_channel();
    let refusing = Arc::new(Mutex::new(None));
    let hung_up = Arc::new(AtomicUsize::new(0));
    let listen = Streams {
        incoming,
        refusing: Arc::clone(&refusing),
        hung_up: Arc::clone(&hung_up),
    };
    let (outbox, inbox) = mailbox();
    let end = serve(runtime.handle(), listen, outbox.clone());
    let (discovery, _network) = fake_discovery();
    let ports = Ports {
        discovery: Box::new(discovery),
        transport: Box::new(Wire::new().join(fingerprint(1))),
        presenter: Box::new(end.presenter),
        notifier: Box::new(end.notifier),
        store: Box::new(MemoryFolder::new().open()),
        input_capture: Box::new(FakeInputCapture::new()),
        clipboard: Box::new(FakeClipboard::default()),
        airdrop: Box::new(burrow_testkit::FakeAirDrop::default()),
        input_emulation: Box::new(FakeInputEmulation::new()),
        commands: Box::new(burrow_testkit::FakeCommands::default()),
        remote: Box::new(burrow_testkit::SshNetwork::new().remote()),
        clock: Box::new(ManualClock::default()),
    };
    let state = State::new(computer_with_fingerprint(1, "studio"), fingerprint(1));
    let thread = thread::spawn(move || run(state, ports, &inbox));
    Core {
        runtime,
        windows,
        refusing,
        hung_up,
        outbox,
        thread,
    }
}

impl Core {
    /// A window that opens the pipe and says hello.
    fn open_window(&self) -> Result<Window, Error> {
        let (window_side, core_side) = tokio::io::duplex(64 * 1024);
        self.windows
            .send(core_side)
            .expect("the core's end listens");
        let greeted = self.runtime.block_on(greet(window_side))?;
        let presenter = RecordingPresenter::default();
        let notifier = RecordingNotifier::default();
        let (hung_up, heard_hang_up) = mpsc::channel();
        let end = greeted.carry(
            self.runtime.handle(),
            Box::new(presenter.clone()),
            Box::new(notifier),
            move || {
                let _ = hung_up.send(());
            },
        );
        Ok(Window::relaying(end, presenter, heard_hang_up))
    }

    fn wait_for_hang_ups(&self, count: usize) {
        let give_up = std::time::Instant::now() + PATIENCE;
        while self.hung_up.load(Ordering::SeqCst) < count {
            assert!(
                std::time::Instant::now() < give_up,
                "the core's end hung up on {count} windows"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Quits the core; the runtime, which carries the windows' ends too, is handed back to outlive it.
    fn quit(self) -> Runtime {
        self.outbox.send(Msg::Quit);
        self.thread.join().expect("the core loop ends on Quit");
        self.runtime
    }
}

/// A window, its relay on a thread as in the app.
struct Window {
    outbox: Outbox,
    presenter: RecordingPresenter,
    heard_hang_up: mpsc::Receiver<()>,
    relay: JoinHandle<()>,
}

impl Window {
    fn relaying(
        end: WindowEnd,
        presenter: RecordingPresenter,
        heard_hang_up: mpsc::Receiver<()>,
    ) -> Self {
        let (outbox, inbox) = mailbox();
        let relay = thread::spawn(move || end.relay(&inbox));
        Self {
            outbox,
            presenter,
            heard_hang_up,
            relay,
        }
    }

    fn close(self) {
        self.outbox.send(Msg::Quit);
        self.relay.join().expect("the relay ends on Quit");
        self.heard_hang_up
            .recv_timeout(PATIENCE)
            .expect("a closed window stops talking to its core");
    }
}

#[test]
fn a_window_shows_the_core_and_what_it_does_reaches_the_core() {
    let core = start_core();
    let window = core.open_window().expect("the core welcomes the window");

    let shown = window
        .presenter
        .wait_for("the core's computer", |snapshot| {
            snapshot.sharing == Sharing::On
        });
    assert_eq!(shown.this_fingerprint, fingerprint(1));

    window.outbox.send(Msg::StopSharing);
    window.presenter.wait_for("sharing stopped", |snapshot| {
        snapshot.sharing == Sharing::Stopped
    });

    window.close();
    core.wait_for_hang_ups(1);
    core.quit();
}

#[test]
fn a_window_the_core_refuses_hears_why() {
    let core = start_core();
    *core.refusing.lock().expect("not poisoned") = Some(Refusal::NotSignedInThere);

    let refused = core.open_window();

    assert!(matches!(
        refused,
        Err(Error::Refused(Refusal::NotSignedInThere))
    ));
    core.wait_for_hang_ups(1);
    core.quit();
}

#[test]
fn the_next_window_gets_the_core_as_it_is_now() {
    let core = start_core();
    let first = core.open_window().expect("the core welcomes the window");
    first.outbox.send(Msg::StopSharing);
    first.presenter.wait_for("sharing stopped", |snapshot| {
        snapshot.sharing == Sharing::Stopped
    });
    first.close();
    core.wait_for_hang_ups(1);

    let second = core
        .open_window()
        .expect("the core welcomes the next window");

    let shown = second.presenter.wait_for("the newest snapshot", |_| true);
    assert_eq!(shown.sharing, Sharing::Stopped);
    second.close();
    core.quit();
}

#[test]
fn when_the_core_ends_its_window_is_told() {
    let core = start_core();
    let window = core.open_window().expect("the core welcomes the window");
    window
        .presenter
        .wait_for("the core's computer", |snapshot| {
            snapshot.sharing == Sharing::On
        });

    let _runtime = core.quit();

    window
        .heard_hang_up
        .recv_timeout(PATIENCE)
        .expect("the window hears that its core hung up");
}
