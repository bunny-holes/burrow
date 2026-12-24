//! The remote port with a fake `ssh`: what it is asked to run, what it is given, and how each way it can end reaches
//! the core.

use std::collections::VecDeque;
use std::io;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use burrow_app::port::Sink;
use burrow_app::port::remote::{self, Event, Host, Remote};
use burrow_commands::{Ran, Reply, Runner, SshRemote};
use burrow_domain::{Cell, ComputerKey};
use burrow_testkit::build::{computer_with_fingerprint, fingerprint};

/// A fake `ssh`: each run takes the next ending given, and what it was run with is kept.
#[derive(Default)]
struct FakeSsh {
    endings: Mutex<VecDeque<io::Result<Ran>>>,
    runs: Mutex<Vec<(Vec<String>, String)>>,
}

impl FakeSsh {
    fn ending(endings: Vec<io::Result<Ran>>) -> Arc<Self> {
        Arc::new(Self {
            endings: Mutex::new(endings.into()),
            runs: Mutex::default(),
        })
    }

    fn runs(&self) -> Vec<(Vec<String>, String)> {
        self.runs.lock().expect("not poisoned").clone()
    }
}

impl Runner for FakeSsh {
    fn run(&self, arguments: &[String], input: &[u8]) -> io::Result<Ran> {
        self.runs.lock().expect("not poisoned").push((
            arguments.to_vec(),
            String::from_utf8_lossy(input).into_owned(),
        ));
        self.endings
            .lock()
            .expect("not poisoned")
            .pop_front()
            .expect("the test gave an ending for every run")
    }
}

fn answered(reply: &Reply) -> Ran {
    Ran {
        status: Some(0),
        stdout: reply.line().into_bytes(),
        stderr: Vec::new(),
    }
}

fn failed(status: i32, stderr: &str) -> Ran {
    Ran {
        status: Some(status),
        stdout: Vec::new(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

fn host(name: &str) -> Host {
    Host::from_claim(name).expect("a test host is valid")
}

fn air_key() -> ComputerKey {
    ComputerKey::of(&computer_with_fingerprint(8, "air"), fingerprint(8))
}

fn studio_key() -> ComputerKey {
    ComputerKey::of(&computer_with_fingerprint(5, "studio"), fingerprint(5))
}

fn listening() -> (Sink<Event>, Receiver<Event>) {
    let (send, receive) = mpsc::channel();
    let send = Mutex::new(send);
    let sink = Sink::new(move |event| {
        let _ = send.lock().expect("not poisoned").send(event);
    });
    (sink, receive)
}

fn heard(receive: &Receiver<Event>) -> Event {
    receive
        .recv_timeout(Duration::from_secs(10))
        .expect("the remote port answers")
}

fn fetched(ssh: &Arc<FakeSsh>) -> Result<ComputerKey, remote::Error> {
    let (sink, receive) = listening();
    SshRemote::new(ssh.clone(), None).fetch_key(&host("air"), sink);
    match heard(&receive) {
        Event::KeyHeard { host: heard, key } => {
            assert_eq!(heard, host("air"));
            key
        }
        other @ Event::Introduced { .. } => panic!("not a key: {other:?}"),
    }
}

#[test]
fn the_key_is_asked_of_burrow_relay_over_ssh_that_never_asks() {
    let ssh = FakeSsh::ending(vec![Ok(answered(&Reply::Key(air_key().to_string())))]);

    assert_eq!(fetched(&ssh), Ok(air_key()));
    let runs = ssh.runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].0.join(" "),
        "-T -o BatchMode=yes -o ConnectTimeout=10 -- air burrow relay"
    );
    assert_eq!(runs[0].1, "{\"burrow\":1,\"ask\":\"key\"}\n");
}

#[test]
fn burrow_off_the_path_is_looked_for_where_a_mac_and_windows_keep_it() {
    let ssh = FakeSsh::ending(vec![
        // A shell that says it in Korean, with no code of its own for it.
        Ok(failed(
            1,
            "'burrow'은(는) 내부 또는 외부 명령이 아닙니다.\n",
        )),
        Ok(failed(1, "The system cannot find the path specified.\n")),
        Ok(answered(&Reply::Key(air_key().to_string()))),
    ]);

    assert_eq!(fetched(&ssh), Ok(air_key()));
    let programs: Vec<String> = ssh
        .runs()
        .into_iter()
        .map(|(arguments, _)| arguments[7].clone())
        .collect();
    assert_eq!(
        programs,
        [
            "burrow",
            "/Applications/Burrow.app/Contents/MacOS/burrow",
            r"C:\PROGRA~1\Burrow\burrow.com"
        ]
    );
}

#[test]
fn each_way_ssh_fails_reaches_the_core_as_what_it_is() {
    let not_recognized = "burrow : The term 'burrow' is not recognized as a name of a cmdlet, function, script file, \
                          or executable program.\n";
    let cases: Vec<(Vec<io::Result<Ran>>, remote::Error)> = vec![
        (
            vec![Err(io::Error::from(io::ErrorKind::NotFound))],
            remote::Error::NoSsh,
        ),
        (
            vec![Ok(failed(
                255,
                "Warning: something\nHost key verification failed.\n",
            ))],
            remote::Error::SignIn("Host key verification failed.".into()),
        ),
        (
            vec![
                Ok(failed(1, not_recognized)),
                Ok(failed(127, "")),
                Ok(failed(9009, "")),
            ],
            remote::Error::NoBurrow,
        ),
        (
            vec![
                Ok(failed(9009, "")),
                Ok(failed(1, "The system cannot find the path specified.\n")),
                Ok(failed(1, "Something else.\n")),
            ],
            remote::Error::Failed("The system cannot find the path specified.".into()),
        ),
        (
            vec![Ok(answered(&Reply::Absent(
                "Burrow is not running for this user.".into(),
            )))],
            remote::Error::NotRunning,
        ),
        (
            vec![Ok(answered(&Reply::Refused(
                "That request is from another version of Burrow.".into(),
            )))],
            remote::Error::Refused("That request is from another version of Burrow.".into()),
        ),
        (
            vec![Ok(answered(&Reply::Key("burrow-key not-hex".into())))],
            remote::Error::Failed("its key could not be read".into()),
        ),
        (
            vec![Ok(Ran {
                status: None,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })],
            remote::Error::Failed("it took too long".into()),
        ),
    ];
    for (endings, error) in cases {
        let ssh = FakeSsh::ending(endings);
        assert_eq!(fetched(&ssh), Err(error));
    }
}

#[test]
fn introducing_asks_the_other_burrow_to_trust_this_key_where_this_desk_has_it() {
    let ssh = FakeSsh::ending(vec![
        Ok(answered(&Reply::Done("studio is trusted.".into()))),
        Ok(answered(&Reply::Refused(
            "The desk is full. Take a computer off it first.".into(),
        ))),
    ]);
    let mut remote = SshRemote::new(ssh.clone(), None);
    let (sink, receive) = listening();

    remote.introduce(
        &host("air"),
        &studio_key(),
        Cell::new(3, 1),
        false,
        sink.clone(),
    );
    let first = heard(&receive);
    remote.introduce(&host("air"), &studio_key(), None, true, sink);
    let second = heard(&receive);

    assert_eq!(
        first,
        Event::Introduced {
            host: host("air"),
            result: Ok(())
        }
    );
    assert_eq!(
        second,
        Event::Introduced {
            host: host("air"),
            result: Err(remote::Error::Refused(
                "The desk is full. Take a computer off it first.".into()
            )),
        }
    );
    let inputs: Vec<String> = ssh.runs().into_iter().map(|(_, input)| input).collect();
    assert_eq!(
        inputs,
        [
            format!(
                "{{\"burrow\":1,\"ask\":\"trust\",\"key\":\"{}\",\"at\":[3,1]}}\n",
                studio_key()
            ),
            format!(
                "{{\"burrow\":1,\"ask\":\"trust\",\"key\":\"{}\",\"replace\":true}}\n",
                studio_key()
            ),
        ]
    );
}

#[test]
fn the_hosts_come_from_the_ssh_config_and_none_without_one() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let config = folder.path().join("config");
    std::fs::write(
        &config,
        "Host able-tei\n  HostName 100.64.0.2\nHost *\n  ServerAliveInterval 30\n",
    )
    .expect("the config is written");

    let with_config = SshRemote::new(FakeSsh::ending(Vec::new()), Some(config)).hosts();
    let without = SshRemote::new(
        FakeSsh::ending(Vec::new()),
        Some(folder.path().join("none")),
    )
    .hosts();

    assert_eq!(with_config, [host("able-tei")]);
    assert_eq!(without, []);
}
