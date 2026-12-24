use super::{Effect, Msg, Snapshot, State, update};
use crate::mailbox::{Inbox, Outbox};
use crate::port::Sink;
use crate::port::clock::Clock;
use crate::port::remote_screen::RemoteScreen;
use crate::update::Changed;

/// Handing what changed to the window.
pub trait ScreenPresenter: Send {
    /// Called only when something in the window changed. Must not wait for it to draw.
    fn present(&mut self, snapshot: Snapshot);
}

/// What the window's loop drives.
pub struct Ports {
    pub screen: Box<dyn RemoteScreen>,
    pub presenter: Box<dyn ScreenPresenter>,
    pub clock: Box<dyn Clock>,
    /// The desk's core, which knows the other computer.
    pub desk: Outbox,
}

/// The loop of one window, on the thread that calls it: as the desk's `run`, with the window's own messages. It returns
/// after `Msg::Close`, once the screen is closed.
pub fn run(mut state: State, mut ports: Ports, inbox: &Inbox<Msg>) {
    let mut effects = Vec::new();
    ports.presenter.present(state.snapshot());
    while !state.is_closed() {
        let wait = state.wake_at().map(|at| at.since(ports.clock.now()));
        let msg = inbox.receive_within(wait).unwrap_or(Msg::Woke);
        let changed = update(&mut state, ports.clock.now(), msg, &mut effects);
        for effect in effects.drain(..) {
            perform(effect, &state, &mut ports, inbox);
        }
        if changed == Changed::Yes {
            ports.presenter.present(state.snapshot());
        }
    }
}

fn perform(effect: Effect, state: &State, ports: &mut Ports, inbox: &Inbox<Msg>) {
    match effect {
        Effect::Open {
            host,
            sign_in,
            size,
        } => {
            let outbox = inbox.outbox.clone();
            let sink = Sink::new(move |event| outbox.send(Msg::Screen(event)));
            ports.screen.open(host, sign_in, size, sink);
        }
        Effect::PutIn(input) => ports.screen.put_in(input),
        Effect::Resize(size) => ports.screen.resize(size),
        Effect::Close => ports.screen.close(),
        Effect::AskDesk => {
            let computer = state.computer.id.clone();
            ports.desk.send(crate::Msg::OpenRemoteDesktop(computer));
        }
    }
}
