//! The real channel, in a folder of the test's own: a Unix socket on macOS and Linux, a named pipe on Windows. The test
//! plays the core, answering what the channel hands it, and the terminal, with `ask` and `relay`.

use std::io::{self, Cursor};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::commands::{Answer, Command, Commands, Error, Event, Refusal};
use burrow_app::port::remote::{self, Host, Remote};
use burrow_commands::{
    Endpoint, LocalCommands, Ran, Reply, Runner, SshRemote, Unanswered, relay, request_line,
};
use burrow_domain::ComputerKey;
use burrow_testkit::build::{computer_with_fingerprint, fingerprint};
use tokio::runtime::{Builder, Runtime};

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("a runtime starts")
}

/// An `ssh` that answers each line it is given with `answer`, and keeps where it went and the lines.
struct AnsweringSsh {
    answer: fn(&str) -> Reply,
    runs: Mutex<Vec<(String, String)>>,
}

impl AnsweringSsh {
    fn with(answer: fn(&str) -> Reply) -> Self {
        Self {
            answer,
            runs: Mutex::default(),
        }
    }
}

impl Runner for AnsweringSsh {
    fn run(&self, arguments: &[String], input: &[u8]) -> io::Result<Ran> {
        let line = String::from_utf8_lossy(input).into_owned();
        let stdout = (self.answer)(&line).line().into_bytes();
        let host = arguments[6].clone();
        self.runs.lock().expect("not poisoned").push((host, line));
        Ok(Ran {
            status: Some(0),
            stdout,
            stderr: Vec::new(),
        })
    }
}

/// Asks as a terminal does that has no reason to run `ssh`.
fn ask(endpoint: &Endpoint, command: &Command) -> Result<Reply, Unanswered> {
    let no_ssh = AnsweringSsh::with(|line| panic!("ssh ran with {line}"));
    burrow_commands::ask(endpoint, command, &no_ssh)
}

fn studio_key() -> ComputerKey {
    ComputerKey::of(&computer_with_fingerprint(5, "studio"), fingerprint(5))
}

/// A core that answers every command: its key, or a full desk for anything else.
fn core(commands: Arc<Mutex<LocalCommands>>) -> Sink<Event> {
    let (send, receive) = mpsc::channel::<Event>();
    thread::spawn(move || {
        for Event::Asked { command, asked } in receive {
            let answer = match asked {
                Command::Key => Answer::Key(studio_key()),
                _ => Answer::Refused(Refusal::DeskFull),
            };
            commands
                .lock()
                .expect("not poisoned")
                .answer(command, answer);
        }
    });
    let send = Mutex::new(send);
    Sink::new(move |event| {
        let _ = send.lock().expect("not poisoned").send(event);
    })
}

fn started(endpoint: &Endpoint, runtime: &Runtime) -> Arc<Mutex<LocalCommands>> {
    let commands = Arc::new(Mutex::new(LocalCommands::new(
        endpoint.clone(),
        runtime.handle().clone(),
    )));
    let sink = core(Arc::clone(&commands));
    commands
        .lock()
        .expect("not poisoned")
        .start(sink)
        .expect("the channel opens");
    commands
}

#[test]
fn a_terminal_asks_the_running_app_and_prints_its_answer() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let endpoint = Endpoint::of_data_folder(folder.path());
    let runtime = runtime();
    let commands = started(&endpoint, &runtime);

    let key = ask(&endpoint, &Command::Key).expect("the app answers");
    let trust = ask(
        &endpoint,
        &Command::Trust {
            key: studio_key(),
            at: None,
            replace: false,
        },
    )
    .expect("the app answers");

    assert_eq!(key, Reply::Key(studio_key().to_string()));
    assert_eq!(
        trust,
        Reply::Refused("The desk is full. Take a computer off it first.".into())
    );
    commands.lock().expect("not poisoned").stop();
}

/// The app runs as the system, so it has the terminal run the user's `ssh`: once for the key and once to be trusted.
#[test]
fn a_terminal_that_asks_to_pair_runs_ssh_for_the_app_and_then_hears_its_answer() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let endpoint = Endpoint::of_data_folder(folder.path());
    let runtime = runtime();
    let mut commands = LocalCommands::new(endpoint.clone(), runtime.handle().clone());
    let mut remote = SshRemote::through(commands.terminals());
    let (to_core, inbox) = mpsc::channel();
    let to_core = Mutex::new(to_core);
    commands
        .start(Sink::new(move |event| {
            let _ = to_core.lock().expect("not poisoned").send(event);
        }))
        .expect("the channel opens");
    let app = thread::spawn(move || {
        let Event::Asked { command, asked } = inbox.recv().expect("a terminal asks");
        let Command::PairOverSsh { host, .. } = asked else {
            panic!("not a pairing: {asked:?}");
        };
        let (to_core, hears) = mpsc::channel();
        let to_core = Mutex::new(to_core);
        let sink = Sink::new(move |event| {
            let _ = to_core.lock().expect("not poisoned").send(event);
        });
        remote.fetch_key(&host, sink.clone());
        let key = hears.recv().expect("the key comes");
        remote.introduce(&host, &studio_key(), None, false, sink);
        let introduced = hears.recv().expect("the end comes");
        let computer = computer_with_fingerprint(8, "air");
        commands.answer(command, Answer::PairedOverSsh { computer, host });
        // Kept until the terminal heard it.
        (commands, key, introduced)
    });
    let air = Host::from_claim("air").expect("a test host is valid");
    let ssh = AnsweringSsh::with(|line| {
        if line.contains("trust") {
            Reply::Done("studio is trusted.".into())
        } else {
            Reply::Key(
                ComputerKey::of(&computer_with_fingerprint(8, "air"), fingerprint(8)).to_string(),
            )
        }
    });

    let answer = burrow_commands::ask(
        &endpoint,
        &Command::PairOverSsh {
            host: air.clone(),
            replace: false,
        },
        &ssh,
    );

    assert!(matches!(&answer, Ok(Reply::Done(_))), "{answer:?}");
    let (_commands, key, introduced) = app.join().expect("the app does not panic");
    assert_eq!(
        key,
        remote::Event::KeyHeard {
            host: air.clone(),
            key: Ok(ComputerKey::of(
                &computer_with_fingerprint(8, "air"),
                fingerprint(8)
            )),
        }
    );
    assert_eq!(
        introduced,
        remote::Event::Introduced {
            host: air,
            result: Ok(())
        }
    );
    let trust = request_line(&Command::Trust {
        key: studio_key(),
        at: None,
        replace: false,
    });
    assert_eq!(
        *ssh.runs.lock().expect("not poisoned"),
        [
            ("air".to_owned(), request_line(&Command::Key)),
            ("air".to_owned(), trust)
        ]
    );
}

#[test]
fn relay_passes_a_line_from_ssh_to_the_app_and_its_answer_back() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let endpoint = Endpoint::of_data_folder(folder.path());
    let runtime = runtime();
    let commands = started(&endpoint, &runtime);
    let mut output = Vec::new();

    relay(
        &endpoint,
        Cursor::new(request_line(&Command::Key)),
        &mut output,
    )
    .expect("the relay writes");

    assert_eq!(
        String::from_utf8(output).expect("text"),
        Reply::Key(studio_key().to_string()).line()
    );
    commands.lock().expect("not poisoned").stop();
}

#[test]
fn with_no_app_running_the_terminal_and_the_relay_say_so() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let endpoint = Endpoint::of_data_folder(folder.path());
    let mut output = Vec::new();

    let asked = ask(&endpoint, &Command::Key);
    relay(
        &endpoint,
        Cursor::new(request_line(&Command::Key)),
        &mut output,
    )
    .expect("the relay writes");

    assert!(matches!(asked, Err(Unanswered::NotRunning)), "{asked:?}");
    assert!(
        matches!(
            Reply::read(&String::from_utf8(output).expect("text")),
            Some(Reply::Absent(_))
        ),
        "the other computer hears that no Burrow runs here"
    );
}

#[test]
fn a_second_app_of_the_same_user_cannot_take_the_channel_and_a_stopped_one_frees_it() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let endpoint = Endpoint::of_data_folder(folder.path());
    let runtime = runtime();
    let first = started(&endpoint, &runtime);

    let mut second = LocalCommands::new(endpoint.clone(), runtime.handle().clone());
    let taken = second.start(Sink::new(|_| {}));
    assert!(matches!(taken, Err(Error::Taken(_))), "{taken:?}");

    first.lock().expect("not poisoned").stop();
    // A pipe or socket goes away as the stopped task lets go of it.
    thread::sleep(Duration::from_millis(200));
    assert!(matches!(
        ask(&endpoint, &Command::Key),
        Err(Unanswered::NotRunning)
    ));
    let third = started(&endpoint, &runtime);
    assert!(ask(&endpoint, &Command::Key).is_ok());
    third.lock().expect("not poisoned").stop();
}

#[cfg(unix)]
#[test]
fn a_socket_left_by_an_app_that_ended_is_taken_over() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let endpoint = Endpoint::of_data_folder(folder.path());
    let left = std::os::unix::net::UnixListener::bind(folder.path().join("burrow.sock"))
        .expect("a socket is left");
    drop(left);
    let runtime = runtime();

    let commands = started(&endpoint, &runtime);

    assert!(ask(&endpoint, &Command::Key).is_ok());
    commands.lock().expect("not poisoned").stop();
}

#[test]
fn a_line_too_long_or_not_a_request_is_answered_without_reaching_the_app() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let endpoint = Endpoint::of_data_folder(folder.path());
    let runtime = runtime();
    let (send, received) = mpsc::channel();
    let send = Mutex::new(send);
    let mut commands = LocalCommands::new(endpoint.clone(), runtime.handle().clone());
    commands
        .start(Sink::new(move |event| {
            let _ = send.lock().expect("not poisoned").send(event);
        }))
        .expect("the channel opens");
    let mut output = Vec::new();

    relay(
        &endpoint,
        Cursor::new("{\"burrow\":1,\"ask\":\"wipe\"}\n"),
        &mut output,
    )
    .expect("the relay writes");

    assert!(matches!(
        Reply::read(&String::from_utf8(output).expect("text")),
        Some(Reply::Refused(_))
    ));
    assert_nothing(&received);
    commands.stop();
}

fn assert_nothing(received: &Receiver<Event>) {
    assert!(
        received.recv_timeout(Duration::from_millis(100)).is_err(),
        "nothing reached the core"
    );
}
