//! The window's end: a desk window whose core runs in another process. The core may go and another come while the window
//! stands, as when a Remote Desktop connection moves the session it was in off the computer's screen: the window goes on
//! with the next one.

use std::future::Future;
use std::io;
use std::time::Duration;

use burrow_app::port::notifier::Notifier;
use burrow_app::port::presenter::Presenter;
use burrow_app::{Inbox, Msg, Outbox, Snapshot};
use burrow_domain::WindowFocus;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::wire::{self, FromWindow, Hello, ToWindow};

/// How long the core's end has to answer the window's hello.
const ANSWER_PATIENCE: Duration = Duration::from_secs(5);

/// How long a window that opens waits for a core, as when the service is starting it.
const OPEN_PATIENCE: Duration = Duration::from_secs(5);

/// How long a window that stands waits for the next core. The service gives the one before five seconds to stop, and
/// then may look for the computer's screen every five seconds until Windows settles which session is on it.
const NEXT_CORE_PATIENCE: Duration = Duration::from_secs(30);

/// How soon a pipe that broke before the core's end answered is tried again.
const TRY_AGAIN: Duration = Duration::from_millis(200);

/// Why the window has no core to show.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error)]
pub enum Error {
    #[error("Burrow's service is not running on this computer")]
    NoCore,
    #[error("Burrow's window is already open on this computer")]
    Busy,
    /// The pipe lets in those signed in at this computer, at its screen or over Remote Desktop.
    #[error("only someone signed in to this computer's desktop can open Burrow's window")]
    NotSignedIn,
    /// Someone other than the system made the pipe: the window does not talk to it.
    #[error("the pipe that answered is not Burrow's: the system does not serve it")]
    NotTheSystem,
    #[error("this window is another build of Burrow than the one the service runs")]
    OtherBuild,
    #[error("the pipe to Burrow's core failed: {0}")]
    Failed(String),
}

/// Where a window finds the core that runs now: the named pipe on Windows, streams in a test.
pub trait Reach: Send + Sync + 'static {
    type Pipe: AsyncRead + AsyncWrite + Unpin + Send;

    /// Opens the core's pipe, waiting up to `patience` for a core that is starting.
    fn open(&self, patience: Duration) -> impl Future<Output = Result<Self::Pipe, Error>> + Send;
}

/// A window its core welcomed.
pub struct Reached<R: Reach> {
    runtime: Handle,
    core: R,
    pipe: R::Pipe,
}

/// Opens the pipe of the core that runs now, on `runtime`, and waits for the core to welcome this window.
pub fn reach<R: Reach>(runtime: &Handle, core: R) -> Result<Reached<R>, Error> {
    let pipe = runtime.block_on(welcomed(&core, OPEN_PATIENCE))?;
    Ok(Reached {
        runtime: runtime.clone(),
        core,
        pipe,
    })
}

impl<R: Reach> Reached<R> {
    /// Carries the core's snapshots to `presenter` and its notices to `notifier`, and what the window says, read from its
    /// `inbox`, the other way. Returns when the window says `Quit`, which closes only the window: the core goes on for
    /// the computer's screen. When the core hangs up, the window goes on with the next; an error says why none came.
    /// `window` is the window's own outbox, which wakes this when none does.
    pub fn carry(
        self,
        presenter: Box<dyn Presenter>,
        notifier: Box<dyn Notifier>,
        inbox: &Inbox,
        window: Outbox,
    ) -> Result<(), Error> {
        let Self {
            runtime,
            core,
            pipe,
        } = self;
        let (to_core, said) = mpsc::unbounded_channel();
        let kept = runtime.spawn(async move {
            let shown = Shown {
                presenter,
                notifier,
                last: None,
            };
            let ended = keep(&core, pipe, shown, said).await;
            window.send(Msg::Quit);
            ended
        });
        relay(inbox, &to_core);
        // Nothing is said any more, which ends the task when it did not end first.
        drop(to_core);
        runtime
            .block_on(kept)
            .unwrap_or_else(|error| Err(Error::Failed(error.to_string())))
    }
}

/// Carries what the window says to the pipe's task, until it says `Quit`.
fn relay(inbox: &Inbox, to_core: &mpsc::UnboundedSender<FromWindow>) {
    loop {
        let msg = inbox.receive();
        if matches!(msg, Msg::Quit) {
            return;
        }
        let Some(said) = FromWindow::from_msg(msg) else {
            tracing::debug!("a message the window does not send to its core");
            continue;
        };
        // Once no core is left to hear it, the `Quit` that says so follows.
        let _ = to_core.send(said);
    }
}

/// What the window shows of its core.
struct Shown {
    presenter: Box<dyn Presenter>,
    notifier: Box<dyn Notifier>,
    /// The last snapshot, for what still holds of it once its core is gone.
    last: Option<Snapshot>,
}

impl Shown {
    fn snapshot(&mut self, snapshot: Snapshot) {
        self.last = Some(snapshot.clone());
        self.presenter.present(snapshot);
    }

    /// The core is gone: the desk stands as it was arranged, with nobody connected.
    fn core_gone(&mut self) {
        if let Some(last) = self.last.take() {
            self.presenter.present(last.without_core());
        }
    }
}

/// What the window says, and what of it the next core must hear too.
struct Said {
    messages: mpsc::UnboundedReceiver<FromWindow>,
    /// Whether the window is active. It tells its core only when that changes, so the next core is told again.
    focus: WindowFocus,
}

impl Said {
    /// The next thing the window says; none once it closed.
    async fn next(&mut self) -> Option<FromWindow> {
        let message = self.messages.recv().await?;
        if let FromWindow::Focus(focus) = message {
            self.focus = focus;
        }
        Some(message)
    }

    /// Returns when the window closes. What the user does while no core runs has nobody to do it.
    async fn closed(&mut self) {
        while self.next().await.is_some() {
            tracing::debug!("the window said something while no core runs: left out");
        }
    }
}

/// Keeps the window on the core that runs, one after another, until the window closes.
async fn keep<R: Reach>(
    core: &R,
    mut pipe: R::Pipe,
    mut shown: Shown,
    messages: mpsc::UnboundedReceiver<FromWindow>,
) -> Result<(), Error> {
    let mut said = Said {
        messages,
        focus: WindowFocus::Inactive,
    };
    loop {
        match talk(&mut pipe, &mut shown, &mut said).await {
            Ok(()) => {
                tracing::info!("the window closed");
                return Ok(());
            }
            Err(error) => {
                tracing::info!(%error, "Burrow's core hung up: waiting for the next one");
            }
        }
        shown.core_gone();
        // A core that ended without hanging up leaves its pipe standing while the window holds this end, and the next
        // core cannot make its own until it is gone.
        drop(pipe);
        pipe = tokio::select! {
            next = welcomed(core, NEXT_CORE_PATIENCE) => next?,
            () = said.closed() => return Ok(()),
        };
        tracing::info!("the window goes on with the next core");
        // A pipe that fails here fails again in `talk`, which waits for the core after it.
        let _ = wire::write(&mut pipe, &FromWindow::Focus(said.focus)).await;
    }
}

/// Carries both ways between the window and one core. Ends well when the window closes, and with an error when the core
/// hangs up.
async fn talk(
    pipe: &mut (impl AsyncRead + AsyncWrite + Unpin),
    shown: &mut Shown,
    said: &mut Said,
) -> io::Result<()> {
    let (mut reading, mut writing) = tokio::io::split(pipe);
    let heard = async {
        loop {
            match wire::read::<ToWindow>(&mut reading).await? {
                ToWindow::Snapshot(snapshot) => shown.snapshot(*snapshot),
                ToWindow::Notice(notice) => shown.notifier.notify(&notice),
                ToWindow::BringForward => shown.presenter.bring_forward(),
                ToWindow::Welcome(_) | ToWindow::OtherBuild => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "the core's end greeted the window twice",
                    ));
                }
            }
        }
    };
    let told = async {
        while let Some(message) = said.next().await {
            wire::write(&mut writing, &message).await?;
        }
        Ok(())
    };
    tokio::select! {
        heard = heard => heard,
        told = told => told,
    }
}

/// Opens the core's pipe, says hello and waits for the core's end to welcome the window. A pipe that breaks meanwhile
/// was that of a core on its way out, so it is tried again while `patience` lasts.
async fn welcomed<R: Reach>(core: &R, patience: Duration) -> Result<R::Pipe, Error> {
    let give_up = Instant::now() + patience;
    loop {
        let left = give_up.saturating_duration_since(Instant::now());
        let greeted = async {
            let mut pipe = core.open(left).await?;
            greet(&mut pipe).await?;
            Ok(pipe)
        };
        match greeted.await {
            Err(Error::Failed(why)) if Instant::now() < give_up => {
                tracing::debug!(
                    why,
                    "the pipe broke before the core's end answered: trying again"
                );
                tokio::time::sleep(TRY_AGAIN).await;
            }
            ended => return ended,
        }
    }
}

pub(crate) async fn greet(pipe: &mut (impl AsyncRead + AsyncWrite + Unpin)) -> Result<(), Error> {
    let failed = |error: io::Error| Error::Failed(error.to_string());
    wire::write(pipe, &FromWindow::Hello(Hello::this_build()))
        .await
        .map_err(failed)?;
    let answer = tokio::time::timeout(ANSWER_PATIENCE, wire::read::<ToWindow>(pipe))
        .await
        .map_err(|_| Error::Failed("the core's end did not answer".into()))?
        .map_err(failed)?;
    match answer {
        ToWindow::Welcome(hello) if hello == Hello::this_build() => Ok(()),
        ToWindow::Welcome(_) | ToWindow::OtherBuild => Err(Error::OtherBuild),
        ToWindow::Snapshot(_) | ToWindow::Notice(_) | ToWindow::BringForward => Err(Error::Failed(
            "the core's end did not answer the hello first".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use burrow_testkit::{RecordingNotifier, RecordingPresenter};
    use tokio::io::{DuplexStream, duplex};

    use super::*;

    /// Hands out the pipes of the cores that come, one after another.
    struct Cores(tokio::sync::Mutex<mpsc::UnboundedReceiver<DuplexStream>>);

    impl Reach for Cores {
        type Pipe = DuplexStream;

        async fn open(&self, _patience: Duration) -> Result<DuplexStream, Error> {
            self.0.lock().await.recv().await.ok_or(Error::NoCore)
        }
    }

    async fn heard(core: &mut DuplexStream) -> FromWindow {
        wire::read(core).await.expect("the window says something")
    }

    /// A pipe has one instance, so one still held here would keep the next core from making its own.
    #[tokio::test]
    async fn the_window_lets_go_of_a_pipe_that_failed_before_the_next_core_comes() {
        let (come, cores) = mpsc::unbounded_channel();
        let (window_side, mut first) = duplex(64 * 1024);
        let (say, said) = mpsc::unbounded_channel();
        let shown = Shown {
            presenter: Box::new(RecordingPresenter::default()),
            notifier: Box::new(RecordingNotifier::default()),
            last: None,
        };
        let kept = tokio::spawn(async move {
            keep(
                &Cores(tokio::sync::Mutex::new(cores)),
                window_side,
                shown,
                said,
            )
            .await
        });

        // A second greeting ends the talk while the core's end still stands.
        wire::write(&mut first, &ToWindow::Welcome(Hello::this_build()))
            .await
            .expect("the window's end listens");
        let let_go =
            tokio::time::timeout(Duration::from_secs(5), wire::read::<FromWindow>(&mut first))
                .await
                .expect("the window lets go while no core has come");
        assert!(let_go.is_err(), "nothing is said on a pipe that failed");

        drop(say);
        assert_eq!(kept.await.expect("the task does not panic"), Ok(()));
        drop(come);
    }

    /// The core decides by the window's focus where a notice shows, and the window says it only when it changes.
    #[tokio::test]
    async fn the_next_core_is_told_whether_the_window_is_active() {
        let (come, cores) = mpsc::unbounded_channel();
        let (window_side, mut first) = duplex(64 * 1024);
        let (say, said) = mpsc::unbounded_channel();
        let shown = Shown {
            presenter: Box::new(RecordingPresenter::default()),
            notifier: Box::new(RecordingNotifier::default()),
            last: None,
        };
        let kept = tokio::spawn(async move {
            keep(
                &Cores(tokio::sync::Mutex::new(cores)),
                window_side,
                shown,
                said,
            )
            .await
        });
        say.send(FromWindow::Focus(WindowFocus::Active))
            .expect("the window's end listens");
        assert_eq!(
            heard(&mut first).await,
            FromWindow::Focus(WindowFocus::Active)
        );

        drop(first);
        let (window_side, mut second) = duplex(64 * 1024);
        come.send(window_side).expect("the window looks for a core");
        assert_eq!(
            heard(&mut second).await,
            FromWindow::Hello(Hello::this_build())
        );
        wire::write(&mut second, &ToWindow::Welcome(Hello::this_build()))
            .await
            .expect("the window waits for its welcome");

        assert_eq!(
            heard(&mut second).await,
            FromWindow::Focus(WindowFocus::Active)
        );
        drop(say);
        assert_eq!(kept.await.expect("the task does not panic"), Ok(()));
    }
}
