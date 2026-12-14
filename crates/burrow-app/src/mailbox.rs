use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use crate::msg::Msg;

/// A message channel into the core: the window, the tray and the ports' sinks each hold an `Outbox`.
pub fn mailbox() -> (Outbox, Inbox) {
    let (sender, receiver) = mpsc::channel();
    let outbox = Outbox(sender);
    let inbox = Inbox {
        receiver,
        outbox: outbox.clone(),
    };
    (outbox, inbox)
}

#[derive(Clone)]
pub struct Outbox(mpsc::Sender<Msg>);

impl Outbox {
    pub fn send(&self, msg: Msg) {
        // After Quit the loop is gone and nothing is left to read the message, so a refused send is no error.
        let _ = self.0.send(msg);
    }
}

/// The core's end of the mailbox. It keeps an `Outbox` of its own for the ports' sinks.
pub struct Inbox {
    receiver: mpsc::Receiver<Msg>,
    pub(crate) outbox: Outbox,
}

impl Inbox {
    /// The next message, waiting for it. The core reads its inbox in `run`; a window whose core is in another process
    /// reads its own to carry what it says across.
    ///
    /// # Panics
    ///
    /// Never: the inbox holds an `Outbox` of its own, so the channel stays open while it lives.
    pub fn receive(&self) -> Msg {
        self.receiver.recv().expect(NEVER_CLOSES)
    }

    /// The next message, or `None` once `wait` went by without one. With no `wait`, waits until one comes.
    pub(crate) fn receive_within(&self, wait: Option<Duration>) -> Option<Msg> {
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
