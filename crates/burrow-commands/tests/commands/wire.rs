//! The lines a terminal, `burrow relay` and the running app trade, pinned to a snapshot so a change to them is seen in
//! review: an older Burrow at the other end of SSH reads them.

use std::fmt::Write as _;

use burrow_app::port::commands::{Answer, Command, Refusal, Trusted};
use burrow_app::port::remote::{self, Host};
use burrow_commands::{Reply, read_request, request_line};
use burrow_domain::{Cell, ComputerKey};
use burrow_testkit::build::{computer_with_fingerprint, fingerprint};

fn host(name: &str) -> Host {
    Host::from_claim(name).expect("a test host is valid")
}

fn air_key() -> ComputerKey {
    ComputerKey::of(&computer_with_fingerprint(8, "air"), fingerprint(8))
}

fn commands() -> Vec<Command> {
    vec![
        Command::Key,
        Command::Trust {
            key: air_key(),
            at: None,
            replace: false,
        },
        Command::Trust {
            key: air_key(),
            at: Cell::new(3, 1),
            replace: true,
        },
        Command::PairOverSsh {
            host: host("able-tei"),
            replace: false,
        },
    ]
}

#[test]
fn every_request_reads_back_as_the_command_it_asks() {
    for command in commands() {
        assert_eq!(read_request(request_line(&command).trim_end()), Ok(command));
    }
}

#[test]
fn the_request_lines() {
    let lines: String = commands().iter().map(request_line).collect();
    insta::assert_snapshot!(lines);
}

#[test]
fn the_reply_lines_and_what_a_terminal_prints() {
    let air = computer_with_fingerprint(8, "air");
    let cell = Cell::new(3, 1).expect("a test cell is on the board");
    let answers = [
        Answer::Key(air_key()),
        Answer::Trusted {
            computer: air.clone(),
            how: Trusted::Placed(cell),
        },
        Answer::Trusted {
            computer: air.clone(),
            how: Trusted::Followed(Cell::MIDDLE),
        },
        Answer::Trusted {
            computer: air.clone(),
            how: Trusted::AlreadyOnDesk,
        },
        Answer::PairedOverSsh {
            computer: air.clone(),
            host: host("air"),
        },
        Answer::Refused(Refusal::OwnKey),
        Answer::Refused(Refusal::DeskFull),
        Answer::Refused(Refusal::Busy { host: host("air") }),
        Answer::Refused(Refusal::ReachedItself {
            host: host("localhost"),
        }),
        Answer::Refused(Refusal::NotTheCard {
            host: host("air"),
            card: air.name.clone(),
        }),
        Answer::Refused(Refusal::NoHost {
            card: air.name.clone(),
        }),
        Answer::Refused(Refusal::Remote {
            host: host("air"),
            error: remote::Error::SignIn("Host key verification failed.".into()),
            trusted_here: None,
        }),
        Answer::Refused(Refusal::Remote {
            host: host("air"),
            error: remote::Error::NotRunning,
            trusted_here: Some(air.clone()),
        }),
        Answer::Refused(Refusal::Remote {
            host: host("air"),
            error: remote::Error::NoBurrow,
            trusted_here: None,
        }),
        Answer::Refused(Refusal::Remote {
            host: host("air"),
            error: remote::Error::NoSsh,
            trusted_here: None,
        }),
        Answer::Refused(Refusal::Remote {
            host: host("air"),
            error: remote::Error::Refused("The desk is full. Take a computer off it first.".into()),
            trusted_here: Some(air),
        }),
    ];
    let mut lines = String::new();
    for answer in &answers {
        let reply = Reply::to_answer(answer);
        assert_eq!(Reply::read(&reply.line()), Some(reply.clone()));
        lines.push_str(&reply.line());
    }
    insta::assert_snapshot!(lines);
}

#[test]
fn a_request_that_cannot_be_read_says_why() {
    let mut said = String::new();
    for line in [
        "",
        "not json",
        r#"{"burrow":2,"ask":"key"}"#,
        r#"{"burrow":1,"ask":"format-disk"}"#,
        r#"{"burrow":1,"ask":"trust","key":"482 913"}"#,
        r#"{"burrow":1,"ask":"trust","key":"burrow-key 0808080808080808080808080808080808080808080808080808080808080808 macos air","at":[9,9]}"#,
        r#"{"burrow":1,"ask":"pair-ssh","host":"-oProxyCommand=evil"}"#,
    ] {
        let reply = read_request(line).expect_err("the line is refused");
        let _ = writeln!(said, "{line:?} → {reply:?}");
    }
    insta::assert_snapshot!(said);
}
