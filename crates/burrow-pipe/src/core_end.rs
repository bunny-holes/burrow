//! The core's end: the `Presenter` and `Notifier` of a core whose window runs in another process, and the task that
//! serves that window.

use std::future::Future;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use burrow_app::port::notifier::Notifier;
use burrow_app::port::presenter::Presenter;
use burrow_app::{Msg, Outbox, Snapshot};
use burrow_domain::{Notice, WindowFocus};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::runtime::Handle;
use tokio::sync::{broadcast, watch};

use crate::wire::{self, FromWindow, Hello, Refusal, ToWindow};

/// How long a window that opened the pipe has to say its hello.
const HELLO_PATIENCE: Duration = Duration::from_secs(5);

/// How long to wait before listening again after the pipe failed to take a window.
const AFTER_A_FAILURE: Duration = Duration::from_secs(1);

/// How many notices wait for a slow window before the oldest are dropped.
const NOTICES_WAITING: usize = 64;

/// Where windows come from: the named pipe on Windows, streams in a test.
pub trait Listen: Send + Sync + 'static {
    type Window: AsyncRead + AsyncWrite + Unpin + Send;

    /// Waits for the next window to open the pipe.
    fn accept(&mut self) -> impl Future<Output = io::Result<Self::Window>> + Send;

    /// Whether the window may stay: who opened the pipe. Asked once the window said its hello.
    fn admit(&self, window: &Self::Window) -> Result<(), Refusal>;

    /// Hangs up on a window, so the next can open the pipe.
    fn hang_up(&mut self, window: Self::Window);
}

/// What the core holds to show the screen: it keeps only the newest snapshot, which a window gets when it opens the
/// pipe and then each time it changes.
pub struct PipePresenter {
    newest: watch::Sender<Option<Arc<Snapshot>>>,
}

impl Presenter for PipePresenter {
    fn present(&mut self, snapshot: Snapshot) {
        self.newest.send_replace(Some(Arc::new(snapshot)));
    }
}

/// What the core holds to tell the OS: the window's process shows each notice, as the core's own process cannot
/// show one in the user's session. With no window open there is nobody to tell, and the notice is dropped.
pub struct PipeNotifier {
    notices: broadcast::Sender<Notice>,
}

impl Notifier for PipeNotifier {
    fn notify(&mut self, notice: &Notice) {
        if self.notices.send(notice.clone()).is_err() {
            tracing::debug!(kind = ?notice.kind, "no window to show a notice");
        }
    }
}

/// Both adapters. The bin puts them in `Ports.presenter` and `Ports.notifier`.
pub struct CoreEnd {
    pub presenter: PipePresenter,
    pub notifier: PipeNotifier,
}

/// Serves the windows that open `listen`, one at a time, on `runtime`. Each gets the newest snapshot, then every
/// change and notice; what each says goes to `to_core`. The task ends with the core, when the presenter is dropped.
pub fn serve<L: Listen>(runtime: &Handle, listen: L, to_core: Outbox) -> CoreEnd {
    let (newest, watching) = watch::channel(None);
    let (notices, hearing) = broadcast::channel(NOTICES_WAITING);
    runtime.spawn(serve_windows(listen, watching, hearing, to_core));
    CoreEnd {
        presenter: PipePresenter { newest },
        notifier: PipeNotifier { notices },
    }
}

async fn serve_windows<L: Listen>(
    mut listen: L,
    mut newest: watch::Receiver<Option<Arc<Snapshot>>>,
    notices: broadcast::Receiver<Notice>,
    to_core: Outbox,
) {
    loop {
        let accepted = tokio::select! {
            accepted = listen.accept() => accepted,
            () = core_ended(&mut newest) => return,
        };
        let mut window = match accepted {
            Ok(window) => window,
            Err(error) => {
                tracing::warn!(%error, "the pipe could not take a window");
                tokio::time::sleep(AFTER_A_FAILURE).await;
                continue;
            }
        };
        let served = serve_window(
            &listen,
            &mut window,
            newest.clone(),
            notices.resubscribe(),
            &to_core,
        )
        .await;
        if let Err(error) = served {
            tracing::info!(%error, "the window's pipe ended");
        }
        listen.hang_up(window);
        // A window that is gone shows no notice, whether or not it said it lost the focus before it went.
        to_core.send(Msg::WindowFocus(WindowFocus::Inactive));
    }
}

/// Returns when the core is over: the presenter, which only the core holds, was dropped.
async fn core_ended(newest: &mut watch::Receiver<Option<Arc<Snapshot>>>) {
    while newest.changed().await.is_ok() {}
}

/// Hears the window's hello and asks whether it may stay; then carries what the core shows to it, and what it says to
/// the core, until either end is over.
async fn serve_window<L: Listen>(
    listen: &L,
    window: &mut L::Window,
    mut newest: watch::Receiver<Option<Arc<Snapshot>>>,
    mut notices: broadcast::Receiver<Notice>,
    to_core: &Outbox,
) -> io::Result<()> {
    let hello = tokio::time::timeout(HELLO_PATIENCE, wire::read::<FromWindow>(window))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "the window said no hello"))??;
    let admitted = match hello {
        FromWindow::Hello(hello) if hello == Hello::this_build() => listen.admit(window),
        FromWindow::Hello(_) => Err(Refusal::OtherBuild),
        _ => return Err(out_of_turn("something before its hello")),
    };
    if let Err(refusal) = admitted {
        tracing::info!(%refusal, "a window was refused");
        return wire::write(window, &ToWindow::Refused(refusal)).await;
    }
    wire::write(window, &ToWindow::Welcome(Hello::this_build())).await?;
    tracing::info!("a window opened the desk");
    let (mut reading, mut writing) = tokio::io::split(window);
    tokio::select! {
        heard = hear(&mut reading, to_core) => heard,
        told = tell(&mut writing, &mut newest, &mut notices) => told,
    }
}

/// Carries what the window says to the core, until it hangs up.
async fn hear(window: &mut (impl AsyncRead + Unpin), to_core: &Outbox) -> io::Result<()> {
    loop {
        let said = wire::read::<FromWindow>(window).await?;
        let msg = said
            .into_msg()
            .ok_or_else(|| out_of_turn("a second hello"))?;
        to_core.send(msg);
    }
}

/// Carries the newest snapshot and then each change and notice to the window, until the core is over.
async fn tell(
    window: &mut (impl AsyncWrite + Unpin),
    newest: &mut watch::Receiver<Option<Arc<Snapshot>>>,
    notices: &mut broadcast::Receiver<Notice>,
) -> io::Result<()> {
    let shown = newest.borrow_and_update().clone();
    if let Some(snapshot) = shown {
        wire::write(window, &ToWindow::Snapshot(Box::new((*snapshot).clone()))).await?;
    }
    loop {
        let message = tokio::select! {
            changed = newest.changed() => {
                if changed.is_err() {
                    return Ok(());
                }
                let shown = newest.borrow_and_update().clone();
                let Some(snapshot) = shown else { continue };
                ToWindow::Snapshot(Box::new((*snapshot).clone()))
            }
            notice = notices.recv() => match notice {
                Ok(notice) => ToWindow::Notice(notice),
                Err(broadcast::error::RecvError::Lagged(missed)) => {
                    tracing::debug!(missed, "notices a slow window missed");
                    continue;
                }
                Err(broadcast::error::RecvError::Closed) => return Ok(()),
            },
        };
        wire::write(window, &message).await?;
    }
}

fn out_of_turn(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("the window said {what}"),
    )
}
