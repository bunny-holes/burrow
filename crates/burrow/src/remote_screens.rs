//! What is behind each window with the screen of another computer: a loop on a thread of its own, in the process of the
//! window on every system. What the user types into it, the password first, goes from here to the other computer and
//! nowhere else.

use std::rc::Rc;
use std::thread;

use burrow_app::remote_screen::{Ports, run};
use burrow_app::{Outbox, mailbox};
use burrow_rdp::RdpScreen;
use burrow_ui::StartRemoteScreen;
use tokio::runtime::Handle;

use crate::clock::SystemClock;

/// Starts those loops, their connections on `runtime`. `desk` is the core that knows the other computers.
pub(crate) fn starter(runtime: Handle, desk: Outbox) -> StartRemoteScreen {
    Rc::new(move |state, presenter| {
        let (window, inbox) = mailbox();
        let ports = Ports {
            screen: Box::new(RdpScreen::new(runtime.clone())),
            presenter: Box::new(presenter),
            clock: Box::new(SystemClock::start()),
            desk: desk.clone(),
        };
        let spawned = thread::Builder::new()
            .name("remote-window".into())
            .spawn(move || run(state, ports, &inbox));
        if let Err(error) = spawned {
            // The window stands and nothing answers in it; closing it is all there is to do.
            tracing::error!(%error, "the thread behind a remote screen did not start");
        }
        window
    })
}
