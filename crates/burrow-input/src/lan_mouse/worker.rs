//! The thread a lan-mouse part lives on. Its capture is not `Send`, and both parts spawn local tasks, so each gets a
//! current-thread runtime and a `LocalSet` of its own, and is told what to do through a channel.

use std::future::Future;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tokio::runtime::Builder;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::LocalSet;

/// How long to let what a part left running wind down once it is dropped: the macOS capture shows the cursor again in
/// a task of its own, which only runs when the `LocalSet` is still driven.
const WIND_DOWN: Duration = Duration::from_secs(1);

/// How the thread says whether its part came up.
pub(super) type Ready<E> = mpsc::SyncSender<Result<(), E>>;

pub(super) struct Worker<Command> {
    commands: UnboundedSender<Command>,
    thread: JoinHandle<()>,
}

impl<Command: Send + 'static> Worker<Command> {
    /// Starts the thread and waits until `serve` says it is ready. `serve` runs on the thread, builds the part, reports
    /// through `Ready` and serves `commands` until they end. `lost` is the answer when the thread ends without saying.
    pub(super) fn start<E, Serving>(
        name: &str,
        lost: E,
        serve: impl FnOnce(Ready<E>, UnboundedReceiver<Command>) -> Serving + Send + 'static,
    ) -> Result<Self, E>
    where
        E: Send + 'static,
        Serving: Future<Output = ()>,
    {
        let (commands, received) = unbounded_channel();
        let (ready, readiness) = mpsc::sync_channel(1);
        let Ok(thread) = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || run(serve(ready, received)))
        else {
            return Err(lost);
        };
        match readiness.recv() {
            Ok(Ok(())) => Ok(Self { commands, thread }),
            Ok(Err(error)) => {
                join(thread);
                Err(error)
            }
            Err(_) => {
                join(thread);
                Err(lost)
            }
        }
    }

    /// Tells the part. A thread that ended on its own hears nothing.
    pub(super) fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// A way to tell the part from elsewhere.
    pub(super) fn commands(&self) -> UnboundedSender<Command> {
        self.commands.clone()
    }

    /// Ends the thread: it serves no more commands once the channel closes, and this waits until it is gone.
    pub(super) fn stop(self) {
        drop(self.commands);
        join(self.thread);
    }
}

fn join(thread: JoinHandle<()>) {
    if thread.join().is_err() {
        tracing::error!("a thread of the mouse and keyboard panicked");
    }
}

fn run(serving: impl Future<Output = ()>) {
    let runtime = match Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            // `Ready` is dropped with `serving`, which is how `start` learns it.
            tracing::error!(%error, "no runtime for the mouse and keyboard");
            return;
        }
    };
    let local = LocalSet::new();
    runtime.block_on(async {
        local.run_until(serving).await;
        // Only what `serving` dropped is wound down here: a timeout cuts what never ends.
        let _ = tokio::time::timeout(WIND_DOWN, local).await;
    });
}
