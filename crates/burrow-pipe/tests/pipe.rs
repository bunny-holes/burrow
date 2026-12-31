//! The core and its window in two ends of a pipe, with the real core loop and every other port faked. The named pipe
//! is Windows' alone; here windows come through in-memory streams to whichever core runs now.

use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use burrow_app::port::commands::{Answer, Command};
use burrow_app::{
    ComputerStatus, Ending, ListeningStatus, Msg, Outbox, Ports, Sharing, State, mailbox, run,
};
use burrow_pipe::{Error, Listen, Reach, reach, serve};
use burrow_testkit::build::{computer_with_fingerprint, fingerprint};
use burrow_testkit::{
    FakeClipboard, FakeCommands, FakeInputCapture, FakeInputEmulation, ManualClock, MemoryFolder,
    RecordingNotifier, RecordingPresenter, Wire, fake_discovery,
};
use tokio::io::DuplexStream;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::{mpsc as async_mpsc, watch};

/// Long enough for any machine; a test that waits longer has hung.
const PATIENCE: Duration = Duration::from_secs(10);

/// Windows come through `incoming`.
struct Streams {
    incoming: async_mpsc::UnboundedReceiver<DuplexStream>,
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

    fn hang_up(&mut self, _window: DuplexStream) {
        self.hung_up.fetch_add(1, Ordering::SeqCst);
    }
}

/// Whether a core runs on the computer, and where windows reach it.
#[derive(Clone)]
enum Now {
    Runs(async_mpsc::UnboundedSender<DuplexStream>),
    /// None runs, and one may start.
    Between,
    /// None runs, and none will: a window that looks for one gives up at once, as it does once its patience is over.
    Gone,
}

/// The computer both ends are on. Its cores come and go; a window reaches the one that runs.
#[derive(Clone)]
struct Computer {
    runtime: Arc<Runtime>,
    now: watch::Sender<Now>,
    /// How many more pipes break before the core's end answers, as those of a core on its way out do.
    breaking: Arc<AtomicUsize>,
}

impl Reach for Computer {
    type Pipe = DuplexStream;

    async fn open(&self, _patience: Duration) -> Result<DuplexStream, Error> {
        let mut now = self.now.subscribe();
        let found = now
            .wait_for(|now| !matches!(now, Now::Between))
            .await
            .expect("the computer outlives its windows")
            .clone();
        let Now::Runs(windows) = found else {
            return Err(Error::NoCore);
        };
        let (window_side, core_side) = tokio::io::duplex(64 * 1024);
        let breaks = self
            .breaking
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok();
        if !breaks {
            windows.send(core_side).map_err(|_| Error::NoCore)?;
        }
        Ok(window_side)
    }
}

impl Computer {
    fn new() -> Self {
        let runtime = Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime starts");
        Self {
            runtime: Arc::new(runtime),
            now: watch::Sender::new(Now::Between),
            breaking: Arc::default(),
        }
    }

    /// Opens a window on the core that runs now.
    fn open_window(&self) -> Result<Window, Error> {
        let reached = reach(self.runtime.handle(), self.clone())?;
        let presenter = RecordingPresenter::default();
        let (outbox, inbox) = mailbox();
        let shown = presenter.clone();
        let window = outbox.clone();
        let carrying = thread::spawn(move || {
            reached.carry(
                Box::new(shown),
                Box::new(RecordingNotifier::default()),
                &inbox,
                window,
            )
        });
        Ok(Window {
            outbox,
            presenter,
            carrying,
        })
    }

    /// Starts a core whose window end is a pipe, for this computer's screen.
    fn start_core(&self) -> Core {
        let (windows, incoming) = async_mpsc::unbounded_channel();
        let hung_up = Arc::new(AtomicUsize::new(0));
        let listen = Streams {
            incoming,
            hung_up: Arc::clone(&hung_up),
        };
        let (outbox, inbox) = mailbox();
        let end = serve(self.runtime.handle(), listen, outbox.clone());
        let (discovery, _network) = fake_discovery();
        let commands = FakeCommands::default();
        let ports = Ports {
            network: Box::new(burrow_testkit::FakeNetwork::default()),
            discovery: Box::new(discovery),
            transport: Box::new(Wire::new().join(fingerprint(1))),
            presenter: Box::new(end.presenter),
            notifier: Box::new(end.notifier),
            store: Box::new(MemoryFolder::at_home().open()),
            input_capture: Box::new(FakeInputCapture::new()),
            clipboard: Box::new(FakeClipboard::default()),
            updates: Box::new(burrow_testkit::FakeUpdates::default()),
            airdrop: Box::new(burrow_testkit::FakeAirDrop::default()),
            remote_desktop: Box::new(burrow_testkit::FakeRemoteDesktop::default()),
            shown_certificate: Box::new(burrow_testkit::FakeShownCertificate::default()),
            input_emulation: Box::new(FakeInputEmulation::new()),
            commands: Box::new(commands.clone()),
            remote: Box::new(burrow_testkit::SshNetwork::new().remote()),
            clock: Box::new(ManualClock::default()),
        };
        let state = State::new(computer_with_fingerprint(1, "studio"), fingerprint(1));
        let thread = thread::spawn(move || run(state, ports, &inbox));
        self.now.send_replace(Now::Runs(windows));
        Core {
            hung_up,
            outbox,
            commands,
            thread,
        }
    }

    /// Ends `core`, as when the screen moves to another session; `then` is what the computer is left with.
    fn end_core(&self, core: Core, then: Now) {
        self.now.send_replace(then);
        core.outbox.send(Msg::Quit);
        core.thread.join().expect("the core loop ends on Quit");
    }
}

struct Core {
    hung_up: Arc<AtomicUsize>,
    outbox: Outbox,
    /// What a terminal says to it, or Burrow opened again.
    commands: FakeCommands,
    thread: JoinHandle<Ending>,
}

impl Core {
    fn wait_for_hang_ups(&self, count: usize) {
        wait_until("the core's end hangs up", || {
            self.hung_up.load(Ordering::SeqCst) >= count
        });
    }
}

fn wait_until(what: &str, is_so: impl Fn() -> bool) {
    let give_up = std::time::Instant::now() + PATIENCE;
    while !is_so() {
        assert!(std::time::Instant::now() < give_up, "{what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// A window, what it says carried on a thread as in the app.
struct Window {
    outbox: Outbox,
    presenter: RecordingPresenter,
    carrying: JoinHandle<Result<(), Error>>,
}

impl Window {
    fn wait_until_sharing(&self, what: &str, sharing: Sharing) {
        self.presenter
            .wait_for(what, |snapshot| snapshot.sharing == sharing);
    }

    fn close(self) {
        self.outbox.send(Msg::Quit);
        assert_eq!(self.ended(), Ok(()));
    }

    /// How the window's talk with its cores ended, once it did.
    fn ended(self) -> Result<(), Error> {
        self.carrying.join().expect("the relay does not panic")
    }
}

#[test]
fn a_window_shows_the_core_and_what_it_does_reaches_the_core() {
    let computer = Computer::new();
    let core = computer.start_core();
    let window = computer
        .open_window()
        .expect("the core welcomes the window");

    let shown = window
        .presenter
        .wait_for("the core's computer", |snapshot| {
            snapshot.sharing == Sharing::On
        });
    assert_eq!(shown.this_fingerprint, fingerprint(1));

    window.outbox.send(Msg::StopSharing);
    window.wait_until_sharing("sharing stopped", Sharing::Stopped);

    window.close();
    core.wait_for_hang_ups(1);
    computer.end_core(core, Now::Gone);
}

#[test]
fn burrow_opened_again_brings_the_window_that_is_open_forward() {
    let computer = Computer::new();
    let core = computer.start_core();
    assert_eq!(
        core.commands.run(Command::Show),
        Answer::Shown,
        "no window, nothing to bring"
    );
    let window = computer
        .open_window()
        .expect("the core welcomes the window");
    window.wait_until_sharing("the core's computer", Sharing::On);
    assert_eq!(window.presenter.brought_forward(), 0);

    core.commands.run(Command::Show);

    wait_until("the window comes forward", || {
        window.presenter.brought_forward() == 1
    });
    window.close();
    computer.end_core(core, Now::Gone);
}

#[test]
fn with_no_core_no_window_opens() {
    let computer = Computer::new();
    computer.now.send_replace(Now::Gone);

    assert_eq!(computer.open_window().err(), Some(Error::NoCore));
}

#[test]
fn a_pipe_that_breaks_before_the_core_answers_is_tried_again() {
    let computer = Computer::new();
    let core = computer.start_core();
    computer.breaking.store(1, Ordering::SeqCst);

    let window = computer
        .open_window()
        .expect("the core welcomes the window the second time");

    window.close();
    computer.end_core(core, Now::Gone);
}

#[test]
fn the_next_window_gets_the_core_as_it_is_now() {
    let computer = Computer::new();
    let core = computer.start_core();
    let first = computer
        .open_window()
        .expect("the core welcomes the window");
    first.outbox.send(Msg::StopSharing);
    first.wait_until_sharing("sharing stopped", Sharing::Stopped);
    first.close();
    core.wait_for_hang_ups(1);

    let second = computer
        .open_window()
        .expect("the core welcomes the next window");

    let shown = second.presenter.wait_for("the newest snapshot", |_| true);
    assert_eq!(shown.sharing, Sharing::Stopped);
    second.close();
    computer.end_core(core, Now::Gone);
}

/// As when a Remote Desktop connection moves the session off the computer's screen: the service ends the core there and
/// starts one in the session on the screen now.
#[test]
fn a_window_goes_on_with_the_next_core() {
    let computer = Computer::new();
    let first = computer.start_core();
    let window = computer
        .open_window()
        .expect("the core welcomes the window");
    window.wait_until_sharing("the first core", Sharing::On);

    computer.end_core(first, Now::Between);
    let between = window
        .presenter
        .wait_for("no core", |snapshot| snapshot.sharing == Sharing::Stopped);
    assert_eq!(between.this_fingerprint, fingerprint(1));
    assert_eq!(between.listening, ListeningStatus::Off);
    assert_eq!(between.desk.len(), 1);
    assert_eq!(between.desk[0].status, ComputerStatus::ThisComputer);

    let seen = window.presenter.count();
    let second = computer.start_core();
    window
        .presenter
        .wait_for_after(seen, "the next core", |snapshot| {
            snapshot.sharing == Sharing::On
        });
    let seen = window.presenter.count();
    window.outbox.send(Msg::StopSharing);
    window
        .presenter
        .wait_for_after(seen, "the next core hears the window", |snapshot| {
            snapshot.sharing == Sharing::Stopped
        });

    window.close();
    computer.end_core(second, Now::Gone);
}

#[test]
fn when_no_core_comes_back_the_window_ends_and_says_why() {
    let computer = Computer::new();
    let core = computer.start_core();
    let window = computer
        .open_window()
        .expect("the core welcomes the window");
    window.wait_until_sharing("the core", Sharing::On);

    computer.end_core(core, Now::Gone);

    assert_eq!(window.ended(), Err(Error::NoCore));
}

#[test]
fn a_window_closes_while_no_core_runs() {
    let computer = Computer::new();
    let core = computer.start_core();
    let window = computer
        .open_window()
        .expect("the core welcomes the window");
    window.wait_until_sharing("the core", Sharing::On);
    computer.end_core(core, Now::Between);
    window.wait_until_sharing("no core", Sharing::Stopped);

    window.close();
}
