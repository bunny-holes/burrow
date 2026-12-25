//! The terminals that wait for an answer of the running app. One that asked to pair over SSH may be sent on an errand
//! first. On Windows the app runs as the system, which has none of the user's keys and hosts, so the terminal, which is
//! the user's, runs their `ssh` and says what came back.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use burrow_app::port::commands::{Command, CommandId};
use burrow_app::port::remote::{self, Host};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::wire::Reply;

/// Said of an errand whose terminal was closed before it came back.
const LEFT: &str = "the terminal that asked was closed";

/// The terminals that wait, in the order they asked.
#[derive(Clone, Default)]
pub struct Terminals(Arc<Mutex<BTreeMap<CommandId, Terminal>>>);

struct Terminal {
    /// The host it asked to pair with over SSH.
    host: Option<Host>,
    told: UnboundedSender<Told>,
}

/// What a terminal that waits is told.
pub(crate) enum Told {
    Answer(Reply),
    Go(Errand),
}

type CameBack = Box<dyn FnOnce(Result<Reply, remote::Error>) + Send>;

/// A line for the Burrow at the host the terminal named. Whoever sent it always hears of it: an errand dropped on the
/// way says that the terminal is gone.
pub(crate) struct Errand {
    line: String,
    came_back: Option<CameBack>,
}

impl Errand {
    pub(crate) fn line(&self) -> &str {
        &self.line
    }

    pub(crate) fn came_back(mut self, with: Result<Reply, remote::Error>) {
        if let Some(came_back) = self.came_back.take() {
            came_back(with);
        }
    }
}

impl Drop for Errand {
    fn drop(&mut self) {
        if let Some(came_back) = self.came_back.take() {
            came_back(Err(remote::Error::Failed(LEFT.to_owned())));
        }
    }
}

impl Terminals {
    /// Keeps the terminal that asked `asked` until it is answered. What it is told comes out of the receiver.
    pub(crate) fn wait(&self, command: CommandId, asked: &Command) -> UnboundedReceiver<Told> {
        let host = match asked {
            Command::PairOverSsh { host, .. } => Some(host.clone()),
            Command::Show | Command::Key | Command::Trust { .. } => None,
        };
        let (told, hears) = unbounded_channel();
        self.lock().insert(command, Terminal { host, told });
        hears
    }

    /// Answers the terminal of `command`. One that left hears nothing.
    pub(crate) fn answer(&self, command: CommandId, reply: Reply) {
        if let Some(terminal) = self.lock().remove(&command) {
            let _ = terminal.told.send(Told::Answer(reply));
        }
    }

    pub(crate) fn forget(&self, command: CommandId) {
        self.lock().remove(&command);
    }

    /// Answers every terminal that waits.
    pub(crate) fn answer_all(&self, reply: &Reply) {
        for (_, terminal) in std::mem::take(&mut *self.lock()) {
            let _ = terminal.told.send(Told::Answer(reply.clone()));
        }
    }

    /// Sends the terminal that asked to pair with `host` there with `line`. `came_back` hears the answer, or that there
    /// is no such terminal.
    pub(crate) fn send(
        &self,
        host: &Host,
        line: String,
        came_back: impl FnOnce(Result<Reply, remote::Error>) + Send + 'static,
    ) {
        let errand = Errand {
            line,
            came_back: Some(Box::new(came_back)),
        };
        // The first of them: another that asks for the same host meanwhile hears that a pairing runs already.
        let told = self
            .lock()
            .values()
            .find(|terminal| terminal.host.as_ref() == Some(host))
            .map(|terminal| terminal.told.clone());
        // Dropped when there is none, or it left, which says so.
        if let Some(told) = told {
            let _ = told.send(Told::Go(errand));
        }
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<CommandId, Terminal>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};

    use super::*;

    fn host(name: &str) -> Host {
        Host::from_claim(name).expect("a test host is valid")
    }

    fn pairing_with(name: &str) -> Command {
        Command::PairOverSsh {
            host: host(name),
            replace: false,
        }
    }

    /// Sends the terminal of `name` with a line, and gives what comes back.
    fn send(terminals: &Terminals, name: &str) -> Receiver<Result<Reply, remote::Error>> {
        let (came_back, hears) = channel();
        terminals.send(&host(name), "the line\n".to_owned(), move |answer| {
            came_back.send(answer).expect("the test waits");
        });
        hears
    }

    fn errand(hears: &mut UnboundedReceiver<Told>) -> Errand {
        match hears.try_recv() {
            Ok(Told::Go(errand)) => errand,
            Ok(Told::Answer(reply)) => panic!("an answer: {reply:?}"),
            Err(error) => panic!("nothing: {error}"),
        }
    }

    fn left() -> Result<Reply, remote::Error> {
        Err(remote::Error::Failed(LEFT.to_owned()))
    }

    #[test]
    fn the_first_that_asked_for_the_host_goes() {
        let terminals = Terminals::default();
        let mut key = terminals.wait(CommandId::new(1), &Command::Key);
        let mut air = terminals.wait(CommandId::new(2), &pairing_with("air"));
        let mut studio = terminals.wait(CommandId::new(3), &pairing_with("studio"));
        let mut late = terminals.wait(CommandId::new(4), &pairing_with("studio"));

        let came_back = send(&terminals, "studio");

        let sent = errand(&mut studio);
        assert_eq!(sent.line(), "the line\n");
        sent.came_back(Ok(Reply::Done("Trusted.".into())));
        assert_eq!(came_back.recv(), Ok(Ok(Reply::Done("Trusted.".into()))));
        for other in [&mut key, &mut air, &mut late] {
            assert!(other.try_recv().is_err(), "only one goes");
        }
    }

    #[test]
    fn who_sent_an_errand_hears_when_the_terminal_is_gone() {
        let terminals = Terminals::default();
        assert_eq!(send(&terminals, "air").recv(), Ok(left()), "it never came");

        let mut air = terminals.wait(CommandId::new(1), &pairing_with("air"));
        let on_its_way = send(&terminals, "air");
        drop(errand(&mut air));
        assert_eq!(on_its_way.recv(), Ok(left()), "it left on the way");

        drop(air);
        assert_eq!(send(&terminals, "air").recv(), Ok(left()), "it left before");
    }

    #[test]
    fn an_answered_terminal_waits_no_more() {
        let terminals = Terminals::default();
        let mut air = terminals.wait(CommandId::new(1), &pairing_with("air"));

        terminals.answer(CommandId::new(1), Reply::Done("Paired.".into()));

        assert!(matches!(air.try_recv(), Ok(Told::Answer(Reply::Done(_)))));
        assert_eq!(send(&terminals, "air").recv(), Ok(left()));
    }
}
