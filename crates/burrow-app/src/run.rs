use std::collections::VecDeque;

use crate::effect::Effect;
use crate::mailbox::{Inbox, Outbox};
use crate::msg::Msg;
use crate::port::Sink;
use crate::port::clock::Clock;
use crate::port::discovery::Discovery;
use crate::port::notifier::Notifier;
use crate::port::presenter::Presenter;
use crate::port::store::Store;
use crate::port::transport::Transport;
use crate::state::State;
use crate::update::{Changed, update};

/// The adapters the loop drives: the real ones in the bin, fakes in the tests.
pub struct Ports {
    pub discovery: Box<dyn Discovery>,
    pub transport: Box<dyn Transport>,
    pub presenter: Box<dyn Presenter>,
    pub notifier: Box<dyn Notifier>,
    pub store: Box<dyn Store>,
    pub clock: Box<dyn Clock>,
}

/// The core loop, on the thread that calls it. For each message it reads the clock once, calls `update`, hands each
/// effect to its port and, when something changed, a snapshot to the screen. It returns after `Msg::Quit`, once
/// every port is stopped.
pub fn run(mut state: State, mut ports: Ports, inbox: &Inbox) {
    let mut effects = Vec::new();
    // What a port answers at once is handled before anything else in the mailbox.
    let mut replies = VecDeque::new();
    let mut msg = Msg::Started;
    loop {
        let changed = update(&mut state, ports.clock.now(), msg, &mut effects);
        for effect in effects.drain(..) {
            replies.extend(perform(effect, &mut ports, &inbox.outbox));
        }
        if changed == Changed::Yes {
            ports.presenter.present(state.snapshot());
        }
        if state.has_quit() {
            return;
        }
        msg = replies.pop_front().unwrap_or_else(|| inbox.receive());
    }
}

fn perform(effect: Effect, ports: &mut Ports, outbox: &Outbox) -> Option<Msg> {
    match effect {
        Effect::StartDiscovery {
            this_computer,
            port,
        } => ports
            .discovery
            .start(&this_computer, port, sink_to_core(outbox))
            .err()
            .map(Msg::DiscoveryFailed),
        Effect::StopDiscovery => {
            ports.discovery.stop();
            None
        }
        Effect::Listen(range) => Some(match ports.transport.start(range, sink_to_core(outbox)) {
            Ok(port) => Msg::Listening(port),
            Err(error) => Msg::ListeningFailed(error),
        }),
        Effect::StopListening => {
            ports.transport.stop();
            None
        }
        Effect::Connect(address) => {
            ports.transport.connect(address);
            None
        }
        Effect::CloseConnection(connection) => {
            ports.transport.close(connection);
            None
        }
        Effect::Notify(notice) => {
            ports.notifier.notify(&notice);
            None
        }
        Effect::RecallDesk => Some(Msg::DeskRecalled(ports.store.desk())),
        Effect::KeepDesk(placed) => ports.store.keep_desk(&placed).err().map(Msg::DeskNotKept),
    }
}

/// A port's events go into the mailbox as the messages they mean.
fn sink_to_core<E>(outbox: &Outbox) -> Sink<E>
where
    Msg: From<E>,
    E: 'static,
{
    let to_core = outbox.clone();
    Sink::new(move |event| to_core.send(Msg::from(event)))
}
