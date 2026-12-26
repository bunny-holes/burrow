use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use crate::msg::Msg;

/// A message channel into a core: the window, the tray and the ports' sinks each hold an `Outbox`. The messages are the
/// desk's, or those of a window with a loop of its own (`remote_screen`).
pub fn mailbox<M>() -> (Outbox<M>, Inbox<M>) {
    let (sender, receiver) = mpsc::channel();
    let outbox = Outbox { sender, run: None };
    let inbox = Inbox {
        receiver,
        outbox: outbox.clone(),
    };
    (outbox, inbox)
}

pub struct Outbox<M = Msg> {
    sender: mpsc::Sender<Sent<M>>,
    /// The run of the port that sends, if a port does that can be stopped.
    run: Option<Run>,
}

struct Sent<M> {
    msg: M,
    run: Option<Run>,
}

/// One run of a port, from its start to its stop. What the port told in it holds no longer than the run: it is not read
/// from the mailbox any more once the port was stopped, even when the port runs again by then.
#[derive(Clone, Default)]
pub(crate) struct Run {
    ended: Arc<AtomicBool>,
}

impl Run {
    pub(crate) fn end(&self) {
        // Set and read on the core's thread.
        self.ended.store(true, Ordering::Relaxed);
    }

    fn has_ended(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }
}

impl<M> Clone for Outbox<M> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            run: self.run.clone(),
        }
    }
}

impl<M> Outbox<M> {
    pub fn send(&self, msg: M) {
        let run = self.run.clone();
        // After Quit the loop is gone and nothing is left to read the message, so a refused send is no error.
        let _ = self.sender.send(Sent { msg, run });
    }

    /// An outbox for a port, for this run of it alone.
    pub(crate) fn during(&self, run: &Run) -> Self {
        Self {
            sender: self.sender.clone(),
            run: Some(run.clone()),
        }
    }
}

/// The core's end of the mailbox. It keeps an `Outbox` of its own for the ports' sinks.
pub struct Inbox<M = Msg> {
    receiver: mpsc::Receiver<Sent<M>>,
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
        loop {
            if let Some(msg) = still_so(self.receiver.recv().expect(NEVER_CLOSES)) {
                return msg;
            }
        }
    }

    /// The next message, or `None` once `wait` went by without one. With no `wait`, waits until one comes.
    pub(crate) fn receive_within(&self, wait: Option<Duration>) -> Option<M> {
        let Some(wait) = wait else {
            return Some(self.receive());
        };
        loop {
            match self.receiver.recv_timeout(wait) {
                // What holds no more was there before its port stopped, so no time went by waiting for it.
                Ok(sent) => {
                    if let Some(msg) = still_so(sent) {
                        return Some(msg);
                    }
                }
                Err(RecvTimeoutError::Timeout) => return None,
                Err(RecvTimeoutError::Disconnected) => panic!("{NEVER_CLOSES}"),
            }
        }
    }
}

fn still_so<M>(sent: Sent<M>) -> Option<M> {
    (!sent.run.is_some_and(|run| run.has_ended())).then_some(sent.msg)
}

const NEVER_CLOSES: &str = "the inbox holds a sender of its own, so the channel never closes";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_told_in_a_run_that_ended_is_not_read_any_more() {
        let (outbox, inbox) = mailbox();
        let (first, second) = (Run::default(), Run::default());
        outbox.during(&first).send("the first run");
        outbox.send("the window");
        first.end();
        outbox.during(&second).send("the second run");

        let now = Some(Duration::ZERO);
        assert_eq!(inbox.receive(), "the window");
        assert_eq!(inbox.receive_within(now), Some("the second run"));
        assert_eq!(inbox.receive_within(now), None);
    }
}
