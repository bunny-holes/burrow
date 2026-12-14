//! A terminal and SSH without either: `FakeCommands` takes commands from the test as a terminal would give them, and
//! `FakeRemote` reaches other computers' `FakeCommands` by host name on an `SshNetwork`, as `ssh <host> burrow relay`
//! reaches their running Burrow.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;

use burrow_app::port::Sink;
use burrow_app::port::commands::{self, Answer, Command, CommandId, Commands};
use burrow_app::port::remote::{self, Host, Remote};
use burrow_domain::{Cell, ComputerKey};

use super::{Observed, lock};

#[derive(Default)]
struct Terminal {
    sink: Option<Sink<commands::Event>>,
    asked: u64,
    answers: Vec<(CommandId, Answer)>,
}

/// The commands port of one running core, with the test as the terminal.
#[derive(Clone)]
pub struct FakeCommands {
    record: Arc<Observed<Terminal>>,
}

impl Default for FakeCommands {
    fn default() -> Self {
        Self {
            record: Observed::new(),
        }
    }
}

impl FakeCommands {
    /// Gives the running core a command, once it takes them. The answer comes with `answer_to`.
    pub fn ask(&self, asked: Command) -> CommandId {
        self.record
            .wait_until("taking commands", |terminal| terminal.sink.is_some());
        let (command, sink) = self.record.change(|terminal| {
            terminal.asked += 1;
            (
                CommandId::new(terminal.asked),
                terminal
                    .sink
                    .clone()
                    .expect("taking commands, as waited for"),
            )
        });
        sink.send(commands::Event::Asked { command, asked });
        command
    }

    /// The answer to `command`, once the core gave it.
    pub fn answer_to(&self, command: CommandId) -> Answer {
        self.record
            .wait_until("an answer to a command", |terminal| {
                terminal.answers.iter().any(|(id, _)| *id == command)
            });
        let terminal = self.record.lock();
        terminal
            .answers
            .iter()
            .find(|(id, _)| *id == command)
            .map(|(_, answer)| answer.clone())
            .expect("answered, as waited for")
    }

    /// Asks and waits for the answer.
    pub fn run(&self, asked: Command) -> Answer {
        let command = self.ask(asked);
        self.answer_to(command)
    }
}

impl Commands for FakeCommands {
    fn start(&mut self, sink: Sink<commands::Event>) -> Result<(), commands::Error> {
        self.record.change(|terminal| terminal.sink = Some(sink));
        Ok(())
    }

    fn answer(&mut self, command: CommandId, answer: Answer) {
        self.record
            .change(|terminal| terminal.answers.push((command, answer)));
    }

    fn stop(&mut self) {
        self.record.change(|terminal| terminal.sink = None);
    }
}

/// What answers at a host.
#[derive(Clone)]
enum AtHost {
    /// A running core, through its commands.
    Burrow(FakeCommands),
    /// SSH fails on the way there.
    Fails(remote::Error),
}

/// The hosts the user can reach over SSH, each with what answers there. `FakeRemote`s made from it share it.
#[derive(Clone, Default)]
pub struct SshNetwork {
    hosts: Arc<Mutex<HashMap<String, AtHost>>>,
    /// The hosts of the user's SSH config, in its order.
    config: Arc<Mutex<Vec<Host>>>,
}

impl SshNetwork {
    pub fn new() -> Self {
        Self::default()
    }

    /// `host` reaches the core behind `commands`, and the user's SSH config names it.
    pub fn add(&self, host: &str, commands: &FakeCommands) {
        self.set(host, AtHost::Burrow(commands.clone()));
    }

    /// SSH to `host` fails with `error`, though the user's SSH config names it.
    pub fn fail(&self, host: &str, error: remote::Error) {
        self.set(host, AtHost::Fails(error));
    }

    fn set(&self, host: &str, at: AtHost) {
        lock(&self.hosts).insert(host.to_owned(), at);
        lock(&self.config).push(Host::from_claim(host).expect("a test host is valid"));
    }

    /// A remote port on this network, for one core.
    pub fn remote(&self) -> FakeRemote {
        FakeRemote {
            network: self.clone(),
            asked: Arc::default(),
        }
    }

    fn at(&self, host: &Host) -> Option<AtHost> {
        lock(&self.hosts).get(host.as_str()).cloned()
    }
}

/// The remote port of one core: what it asks of a host is asked of what answers there, on a thread of its own as SSH
/// runs, so the core never waits.
#[derive(Clone)]
pub struct FakeRemote {
    network: SshNetwork,
    asked: Arc<Mutex<Vec<String>>>,
}

impl FakeRemote {
    /// What this core asked over SSH so far, as `key <host>` or `trust <host>`.
    pub fn asked(&self) -> Vec<String> {
        lock(&self.asked).clone()
    }

    fn reach(
        &self,
        host: &Host,
        what: &str,
        ask: Command,
        answered: impl FnOnce(Result<Answer, remote::Error>) + Send + 'static,
    ) {
        lock(&self.asked).push(format!("{what} {host}"));
        let at = self.network.at(host);
        thread::spawn(move || {
            let answer = match at {
                Some(AtHost::Burrow(commands)) => Ok(commands.run(ask)),
                Some(AtHost::Fails(error)) => Err(error),
                None => Err(remote::Error::SignIn(
                    "Could not resolve hostname: nodename nor servname provided".into(),
                )),
            };
            answered(answer);
        });
    }
}

/// How the other Burrow's refusal reaches this one: as words, as the real adapter reads them off the wire.
fn refused(answer: &Answer) -> remote::Error {
    remote::Error::Refused(format!("{answer:?}"))
}

impl Remote for FakeRemote {
    fn hosts(&mut self) -> Vec<Host> {
        lock(&self.network.config).clone()
    }

    fn fetch_key(&mut self, host: &Host, sink: Sink<remote::Event>) {
        let host = host.clone();
        self.reach(&host.clone(), "key", Command::Key, move |answer| {
            let key = answer.and_then(|answer| match answer {
                Answer::Key(key) => Ok(key),
                other => Err(refused(&other)),
            });
            sink.send(remote::Event::KeyHeard { host, key });
        });
    }

    fn introduce(
        &mut self,
        host: &Host,
        key: &ComputerKey,
        at: Option<Cell>,
        replace: bool,
        sink: Sink<remote::Event>,
    ) {
        let host = host.clone();
        let trust = Command::Trust {
            key: key.clone(),
            at,
            replace,
        };
        self.reach(&host.clone(), "trust", trust, move |answer| {
            let result = answer.and_then(|answer| match answer {
                Answer::Trusted { .. } => Ok(()),
                other => Err(refused(&other)),
            });
            sink.send(remote::Event::Introduced { host, result });
        });
    }
}
