use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use crate::msg::Msg;

/// A message channel into a core: the window, the tray and the ports' sinks each hold an `Outbox`. The messages are the
/// desk's, or those of a window with a loop of its own (`remote_screen`).
pub fn mailbox<M>() -> (Outbox<M>, Inbox<M>) {
    let (sender, receiver) = mpsc::channel();
    let outbox = Outbox(sender);
    let inbox = Inbox {
        receiver,
        outbox: outbox.clone(),
    };
    (outbox, inbox)
}

pub struct Outbox<M = Msg>(mpsc::Sender<M>);

impl<M> Clone for Outbox<M> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<M> Outbox<M> {
    pub fn send(&self, msg: M) {
        // After Quit the loop is gone and nothing is left to read the message, so a refused send is no error.
        let _ = self.0.send(msg);
    }
}

/// The core's end of the mailbox. It keeps an `Outbox` of its own for the ports' sinks.
pub struct Inbox<M = Msg> {
    receiver: mpsc::Receiver<M>,
    pub(crate) outbox: Outbox<M>,
}

impl<M> Inbox<M> {
    /// The next message, waiting for it. The core reads its inbox in `run`; a window whose core is in another process
    /// reads its own to carry what it says across.
    ///
    /// # Panics
    ///
    /// Never: the inbox holds an `Outbox` of its own, so the channel stays open while it lives.
    pub fn receive(&self) -> M {
        self.receiver.recv().expect(NEVER_CLOSES)
    }

    /// The next message, or `None` once `wait` went by without one. With no `wait`, waits until one comes.
    pub(crate) fn receive_within(&self, wait: Option<Duration>) -> Option<M> {
        let Some(wait) = wait else {
            return Some(self.receive());
        };
        match self.receiver.recv_timeout(wait) {
            Ok(msg) => Some(msg),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => panic!("{NEVER_CLOSES}"),
        }
    }
}

const NEVER_CLOSES: &str = "the inbox holds a sender of its own, so the channel never closes";
