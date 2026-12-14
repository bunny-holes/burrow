//! The window's end: a desk window whose core runs in another process.

use std::io;
use std::time::Duration;

use burrow_app::port::notifier::Notifier;
use burrow_app::port::presenter::Presenter;
use burrow_app::{Inbox, Msg};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::wire::{self, FromWindow, Hello, Refusal, ToWindow};

/// How long the core's end has to answer the window's hello.
const ANSWER_PATIENCE: Duration = Duration::from_secs(5);

/// Why the window could not open the desk.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Burrow's service is not running on this computer")]
    NoCore,
    #[error("Burrow's window is already open on this computer")]
    Busy,
    /// Someone other than the system made the pipe: the window does not talk to it.
    #[error("the pipe that answered is not Burrow's: the system does not serve it")]
    NotTheSystem,
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error("the pipe to Burrow's core failed: {0}")]
    Failed(String),
}

/// A pipe whose core's end welcomed this window.
pub struct Greeted<S> {
    pipe: S,
}

/// Says hello on `pipe` and waits for the core's end to welcome the window.
pub async fn greet<S: AsyncRead + AsyncWrite + Unpin>(mut pipe: S) -> Result<Greeted<S>, Error> {
    let failed = |error: io::Error| Error::Failed(error.to_string());
    wire::write(&mut pipe, &FromWindow::Hello(Hello::this_build()))
        .await
        .map_err(failed)?;
    let answer = tokio::time::timeout(ANSWER_PATIENCE, wire::read::<ToWindow>(&mut pipe))
        .await
        .map_err(|_| Error::Failed("the core's end did not answer".into()))?
        .map_err(failed)?;
    match answer {
        ToWindow::Welcome(hello) if hello == Hello::this_build() => Ok(Greeted { pipe }),
        ToWindow::Welcome(_) => Err(Refusal::OtherBuild.into()),
        ToWindow::Refused(refusal) => Err(refusal.into()),
        ToWindow::Snapshot(_) | ToWindow::Notice(_) => Err(Error::Failed(
            "the core's end did not answer the hello first".into(),
        )),
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> Greeted<S> {
    /// Carries, on `runtime`, the core's snapshots to `presenter` and its notices to `notifier`, and what the window says
    /// the other way. `hung_up` is called once when the core's end hangs up or the window stops talking.
    pub fn carry(
        self,
        runtime: &Handle,
        mut presenter: Box<dyn Presenter>,
        mut notifier: Box<dyn Notifier>,
        hung_up: impl FnOnce() + Send + 'static,
    ) -> WindowEnd {
        let (to_pipe, mut said) = mpsc::unbounded_channel::<FromWindow>();
        let (mut reading, mut writing) = tokio::io::split(self.pipe);
        runtime.spawn(async move {
            let heard = async {
                loop {
                    match wire::read::<ToWindow>(&mut reading).await? {
                        ToWindow::Snapshot(snapshot) => presenter.present(*snapshot),
                        ToWindow::Notice(notice) => notifier.notify(&notice),
                        ToWindow::Welcome(_) | ToWindow::Refused(_) => {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "the core's end greeted the window twice",
                            ));
                        }
                    }
                }
            };
            let told = async {
                while let Some(message) = said.recv().await {
                    wire::write(&mut writing, &message).await?;
                }
                Ok::<(), io::Error>(())
            };
            let ended = tokio::select! {
                heard = heard => heard,
                told = told => told,
            };
            match ended {
                Ok(()) => tracing::info!("the window stopped talking to Burrow's core"),
                Err(error) => tracing::info!(%error, "the pipe to Burrow's core ended"),
            }
            hung_up();
        });
        WindowEnd { to_pipe }
    }
}

/// What the window holds to talk to its core.
pub struct WindowEnd {
    to_pipe: mpsc::UnboundedSender<FromWindow>,
}

impl WindowEnd {
    /// Carries what the window says, read from its `inbox`, to the core, until the window says `Quit`, which closes only
    /// the window: the core goes on for the computer's screen. Returns then.
    pub fn relay(self, inbox: &Inbox) {
        loop {
            let msg = inbox.receive();
            if matches!(msg, Msg::Quit) {
                return;
            }
            let Some(said) = FromWindow::from_msg(msg) else {
                tracing::debug!("a message the window does not send to its core");
                continue;
            };
            // After a hang-up nobody listens; the `Quit` that `hung_up` sends follows.
            let _ = self.to_pipe.send(said);
        }
    }
}
