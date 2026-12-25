//! One Burrow runs for each user (#72). Two would race for the mouse and keyboard, the port and the desk file, so one that
//! is opened while another runs asks that one to come forward, and ends. On Windows, where the core is the service's, it is
//! the user's one window.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use burrow_app::port::commands::Command;
use burrow_commands::{Endpoint, Reply, SystemSsh};
use burrow_store::{Claim, ClaimError, FileStore};

/// How long the Burrow that runs may take to come forward. One opened a moment ago is still on its way up, and one that
/// quits is on its way out.
const PATIENCE: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

const EARLIER_BUILD: &str =
    "An earlier version of Burrow is running. Quit that one, then open this one again.";
const NO_ANSWER: &str =
    "Burrow is running already, but it does not answer. Quit it, then open it again.";

/// What a Burrow that was just opened is to do.
#[derive(Debug)]
pub(crate) enum Start {
    /// Go on: no other runs, and none starts beside this one while the claim is held. There is none where the disk has no
    /// locks.
    Run(Option<Claim>),
    /// End: the one that runs comes forward.
    End,
    /// End, and say why in a window: the one that runs did not come forward.
    SayWhy(&'static str),
}

/// What the Burrow just opened on `store` is to do. Without another, which would answer at `endpoint`, it returns at once.
pub(crate) fn start(store: &FileStore, endpoint: &Endpoint) -> Start {
    start_within(PATIENCE, store, endpoint)
}

fn start_within(patience: Duration, store: &FileStore, endpoint: &Endpoint) -> Start {
    let until = Instant::now() + patience;
    loop {
        // First, so that of two opened at once one gets it, and the other waits for that one to answer.
        let claim = store.claim();
        // The service's core answers with no window open too, so there the claim alone says that one is.
        if cfg!(windows) && !matches!(claim, Err(ClaimError::Taken)) {
            return Start::Run(claim.ok());
        }
        match (claim, ask_to_come_forward(endpoint, until)) {
            (_, Some(Reply::Done(_))) => return Start::End,
            (Err(ClaimError::Taken), _) if Instant::now() < until => thread::sleep(LOOK_AGAIN),
            (Err(ClaimError::Taken), _) => return Start::SayWhy(NO_ANSWER),
            // It answers without a claim: a build from before there was one, which cannot come forward either.
            (_, Some(_)) => return Start::SayWhy(EARLIER_BUILD),
            (claim, None) => return Start::Run(claim.ok()),
        }
    }
}

/// What the Burrow that runs answers; none when none answers before `until`.
fn ask_to_come_forward(endpoint: &Endpoint, until: Instant) -> Option<Reply> {
    let (answered, answer) = mpsc::channel();
    let endpoint = endpoint.clone();
    // Asking blocks for as long as the other takes, so a thread asks, and is left behind when that is too long.
    thread::spawn(move || {
        answered.send(burrow_commands::ask(&endpoint, &Command::Show, &SystemSsh))
    });
    let left = until.saturating_duration_since(Instant::now());
    answer.recv_timeout(left).ok()?.ok()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use burrow_app::port::Sink;
    #[cfg(not(windows))]
    use burrow_app::port::commands::Refusal;
    use burrow_app::port::commands::{Answer, Commands, Event};
    use burrow_commands::LocalCommands;
    use tempfile::TempDir;
    use tokio::runtime::Runtime;

    use super::*;

    /// Long enough for any machine CI runs on.
    const LONG: Duration = Duration::from_secs(10);

    fn folder() -> (TempDir, FileStore) {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let store = FileStore::at(folder.path().join("burrow"));
        (folder, store)
    }

    fn start_within(patience: Duration, store: &FileStore) -> Start {
        let endpoint = Endpoint::of_data_folder(store.folder());
        super::start_within(patience, store, &endpoint)
    }

    /// The part of a Burrow that runs on a folder which another sees: it answers each command with `answer`.
    struct Running {
        commands: Arc<Mutex<LocalCommands>>,
        _runtime: Runtime,
    }

    impl Running {
        fn on(store: &FileStore, answer: Answer) -> Self {
            let runtime = Runtime::new().expect("a runtime");
            let commands = Arc::new(Mutex::new(LocalCommands::new(
                Endpoint::of_data_folder(store.folder()),
                runtime.handle().clone(),
            )));
            let (asked, asking) = mpsc::channel();
            let asked = Mutex::new(asked);
            let answering = Arc::clone(&commands);
            thread::spawn(move || {
                while let Ok(Event::Asked { command, .. }) = asking.recv() {
                    let mut commands = answering.lock().expect("not poisoned");
                    commands.answer(command, answer.clone());
                }
            });
            commands
                .lock()
                .expect("not poisoned")
                .start(Sink::new(move |event| {
                    let _ = asked.lock().expect("not poisoned").send(event);
                }))
                .expect("the channel opens");
            Self {
                commands,
                _runtime: runtime,
            }
        }
    }

    impl Drop for Running {
        fn drop(&mut self) {
            self.commands.lock().expect("not poisoned").stop();
        }
    }

    #[test]
    fn alone_it_runs_and_keeps_the_folder_to_itself() {
        let (_folder, store) = folder();

        let start = start_within(LONG, &store);

        assert!(matches!(start, Start::Run(Some(_))), "{start:?}");
        assert!(matches!(store.claim(), Err(ClaimError::Taken)));
    }

    #[test]
    fn beside_one_that_runs_it_ends_and_that_one_comes_forward() {
        let (_folder, store) = folder();
        let _claim = store.claim().expect("nobody else has it");
        let _running = Running::on(&store, Answer::Shown);

        let start = start_within(LONG, &store);

        assert!(matches!(start, Start::End), "{start:?}");
    }

    #[test]
    fn opened_twice_at_once_the_second_waits_until_the_first_can_answer() {
        let (_folder, store) = folder();
        let _claim = store.claim().expect("nobody else has it");
        let second = {
            let store = FileStore::at(store.folder().to_owned());
            thread::spawn(move || start_within(LONG, &store))
        };
        // It finds the folder taken and nobody answering, however the two threads run.
        let _running = Running::on(&store, Answer::Shown);

        let start = second.join().expect("it does not panic");

        assert!(matches!(start, Start::End), "{start:?}");
    }

    #[test]
    fn beside_one_on_its_way_out_it_runs_once_that_one_is_gone() {
        let (_folder, store) = folder();
        let claim = store.claim().expect("nobody else has it");
        let second = {
            let store = FileStore::at(store.folder().to_owned());
            thread::spawn(move || start_within(LONG, &store))
        };

        drop(claim);

        let start = second.join().expect("it does not panic");
        assert!(matches!(start, Start::Run(Some(_))), "{start:?}");
    }

    #[cfg(windows)]
    #[test]
    fn beside_the_services_core_alone_it_runs() {
        let (_folder, store) = folder();
        let _core = Running::on(&store, Answer::Shown);

        let start = start_within(LONG, &store);

        assert!(matches!(start, Start::Run(Some(_))), "{start:?}");
    }

    #[cfg(not(windows))]
    #[test]
    fn beside_an_earlier_build_it_says_so() {
        let (_folder, store) = folder();
        // It keeps no claim, and refuses what it does not know.
        let _running = Running::on(&store, Answer::Refused(Refusal::OwnKey));

        let start = start_within(LONG, &store);

        assert!(matches!(start, Start::SayWhy(EARLIER_BUILD)), "{start:?}");
    }

    #[test]
    fn beside_one_that_never_answers_it_gives_up_and_says_so() {
        let (_folder, store) = folder();
        let _claim = store.claim().expect("nobody else has it");

        let start = start_within(Duration::from_millis(200), &store);

        assert!(matches!(start, Start::SayWhy(NO_ANSWER)), "{start:?}");
    }
}
