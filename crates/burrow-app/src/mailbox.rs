use std::sync::mpsc;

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
    pub(crate) fn receive(&self) -> Msg {
        self.receiver
            .recv()
            .expect("the inbox holds a sender of its own, so the channel never closes")
    }
}
