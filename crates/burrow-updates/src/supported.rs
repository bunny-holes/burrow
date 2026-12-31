//! The core owns the decision to install. A background task can only offer a staged package.

use crate::{github, platform::Installation};
use burrow_app::port::Sink;
use burrow_app::port::updates::{Error, Event, Release, Updates};
use std::io;
use std::sync::mpsc::{self, Receiver};
use tempfile::TempDir;
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

pub(crate) fn public_key() -> Option<[u8; 32]> {
    let mut key = [0; 32];
    hex::decode_to_slice(option_env!("BURROW_UPDATE_PUBLIC_KEY")?, &mut key).ok()?;
    Some(key)
}

pub(crate) fn local_error(error: &io::Error) -> Error {
    if error.kind() == io::ErrorKind::PermissionDenied {
        Error::PermissionNeeded
    } else {
        Error::Install
    }
}

pub struct GitHubUpdates {
    runtime: Handle,
    installation: Option<Installation>,
    task: Option<JoinHandle<()>>,
    staged: Option<Receiver<TempDir>>,
}

impl GitHubUpdates {
    pub fn new(
        runtime: Handle,
        #[cfg(windows)] for_terminal: crate::platform::ForTerminal,
    ) -> Self {
        Self {
            runtime,
            installation: Installation::here(
                #[cfg(windows)]
                for_terminal,
            ),
            task: None,
            staged: None,
        }
    }
}

impl Updates for GitHubUpdates {
    fn installed(&self) -> Option<Release> {
        self.installation.as_ref().map(|it| it.release)
    }

    fn list(&mut self, sink: Sink<Event>) {
        self.cancel();
        self.task = Some(self.runtime.spawn(async move {
            sink.send(
                github::list()
                    .await
                    .map_or_else(Event::Failed, Event::Listed),
            );
        }));
    }

    fn prepare(&mut self, release: Release, sink: Sink<Event>) {
        self.cancel();
        let Some(installation) = self.installation.clone() else {
            sink.send(Event::Failed(Error::Install));
            return;
        };
        // Each download owns a separate channel. A cancelled one can never supply the next installation.
        let (ready, staged) = mpsc::channel();
        self.staged = Some(staged);
        self.task = Some(self.runtime.spawn(async move {
            match installation.prepare(release).await {
                Ok(stage) => {
                    if ready.send(stage).is_ok() {
                        sink.send(Event::Prepared);
                    }
                }
                Err(error) => sink.send(Event::Failed(error)),
            }
        }));
    }

    fn install(&mut self) -> Result<(), Error> {
        let stage = self
            .staged
            .take()
            .and_then(|rx| rx.try_recv().ok())
            .ok_or(Error::Install)?;
        self.installation
            .as_ref()
            .ok_or(Error::Install)?
            .install(&stage)
    }

    fn cancel(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.staged = None;
    }
}

impl Drop for GitHubUpdates {
    fn drop(&mut self) {
        self.cancel();
    }
}
