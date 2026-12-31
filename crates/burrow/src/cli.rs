//! `burrow key`, `burrow trust`, `burrow pair --ssh` and `burrow relay`: each asks the Burrow that runs, which owns the
//! desk, and prints its answer (#73). Any other arguments are the bin's own (`command`): none opens the app.

use std::io::{self, BufRead, Read, Write};

use burrow_app::port::commands::Command;
use burrow_app::port::remote::Host;
use burrow_commands::{Endpoint, Reply, SystemSsh};
use burrow_domain::{ComputerKey, ComputerName};

/// What a terminal asked for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cli {
    Ask(Command),
    Relay,
    Help,
    /// A command it knows, said wrong: what is wrong with it.
    Wrong(String),
}

/// The exit codes a script can tell apart.
const DONE: i32 = 0;
const REFUSED: i32 = 1;
const WRONG: i32 = 2;
const UNANSWERED: i32 = 3;

pub(crate) const USAGE: &str = "\
Usage:
  burrow                                  Open Burrow.
  burrow --version                        Print the version and exit.
  burrow key                              Print this computer's key, to trust it on another computer.
  burrow trust <key> [--name <name>] [--replace]
                                          Trust the computer whose key this is. `-` reads the key from the input:
                                          `ssh <host> burrow key | burrow trust -`.
  burrow pair --ssh <host> [--replace]    Swap keys with the Burrow at <host> over SSH, so each trusts the other.
  burrow relay                            What `burrow pair --ssh` runs on the other computer.
  burrow service install [--networks private|all] [--allow-from <address>[,<address>...]] [--secure-desktop on|off]
                                          Put Burrow's service on this computer and start it (Windows, as
                                          administrator). The firewall lets other computers in on private networks,
                                          or on `all`, those Windows takes for public too. --allow-from lets in only
                                          these addresses or subnets, and `anyone` all again. --secure-desktop off
                                          leaves the lock screen, the sign-in screen and elevation prompts to whoever
                                          is at this computer. What is left out stays as it was.
  burrow service uninstall                Stop the service and take it off (Windows, as administrator).
  burrow service status                   Say how the service is (Windows).

`key`, `trust`, `pair` and `relay` ask the Burrow running for this user, or on Windows its service, which changes the
desk and says what it did.
--replace: the computer of the same name on the desk is this one under an old key; it takes that one's place.
";

/// The command in `arguments` (without the program), or `None` to open the app.
pub(crate) fn parse(arguments: &[String]) -> Option<Cli> {
    let (first, rest) = arguments.split_first()?;
    let cli = match first.as_str() {
        "key" if rest.is_empty() => Cli::Ask(Command::Key),
        "key" => Cli::Wrong("`burrow key` takes nothing more".into()),
        "trust" => trust(rest, &mut io::stdin().lock()),
        "pair" => pair(rest),
        "relay" if rest.is_empty() => Cli::Relay,
        "relay" => Cli::Wrong("`burrow relay` takes nothing more".into()),
        "help" | "--help" | "-h" => Cli::Help,
        _ => return None,
    };
    Some(cli)
}

fn trust(arguments: &[String], input: &mut impl BufRead) -> Cli {
    let mut words = Vec::new();
    let mut name = None;
    let mut replace = false;
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--replace" => replace = true,
            "--name" => match arguments.next() {
                Some(given) => name = Some(given.clone()),
                None => return Cli::Wrong("--name needs a name".into()),
            },
            _ => words.push(argument.clone()),
        }
    }
    let text = if words == ["-"] {
        let mut line = String::new();
        if Read::take(&mut *input, burrow_commands::MAX_LINE as u64)
            .read_line(&mut line)
            .is_err()
        {
            return Cli::Wrong("the key could not be read from the input".into());
        }
        line
    } else {
        words.join(" ")
    };
    if text.trim().is_empty() {
        return Cli::Wrong(
            "`burrow trust` needs a key: `burrow key` on the other computer prints it".into(),
        );
    }
    let Ok(mut key) = ComputerKey::parse(&text) else {
        return Cli::Wrong(
            "that is not a Burrow key: copy it whole, as `burrow key` prints it".into(),
        );
    };
    if let Some(name) = name {
        let Some(name) = ComputerName::from_claim(&name) else {
            return Cli::Wrong("--name needs a name".into());
        };
        key.name = name;
    }
    Cli::Ask(Command::Trust {
        key,
        at: None,
        replace,
    })
}

fn pair(arguments: &[String]) -> Cli {
    let mut host = None;
    let mut replace = false;
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--replace" => replace = true,
            "--ssh" => match arguments.next().and_then(|given| Host::from_claim(given)) {
                Some(given) => host = Some(given),
                None => return Cli::Wrong("--ssh needs a host SSH can take".into()),
            },
            other => return Cli::Wrong(format!("`burrow pair` does not take {other}")),
        }
    }
    match host {
        Some(host) => Cli::Ask(Command::PairOverSsh { host, replace }),
        None => Cli::Wrong("`burrow pair` needs --ssh <host>".into()),
    }
}

/// Runs the command against the Burrow at `endpoint` and gives the exit code.
pub(crate) fn run(cli: Cli, endpoint: &Endpoint) -> i32 {
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    match cli {
        Cli::Help => {
            let _ = stdout.write_all(USAGE.as_bytes());
            DONE
        }
        Cli::Wrong(why) => {
            let _ = writeln!(stderr, "burrow: {why}\n\n{USAGE}");
            WRONG
        }
        Cli::Relay => match burrow_commands::relay(endpoint, io::stdin().lock(), stdout) {
            Ok(()) => DONE,
            Err(_) => UNANSWERED,
        },
        Cli::Ask(command) => match burrow_commands::ask(endpoint, &command, &SystemSsh) {
            Ok(Reply::Key(said) | Reply::Done(said)) => {
                let _ = writeln!(stdout, "{said}");
                DONE
            }
            Ok(Reply::Refused(said) | Reply::Absent(said)) => {
                let _ = writeln!(stderr, "{said}");
                REFUSED
            }
            Err(unanswered) => {
                let _ = writeln!(stderr, "{unanswered}");
                UNANSWERED
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use burrow_testkit::build::{computer_with_fingerprint, fingerprint};

    use super::*;

    fn parsed(line: &str) -> Option<Cli> {
        let arguments: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        parse(&arguments)
    }

    fn air_key() -> ComputerKey {
        ComputerKey::of(&computer_with_fingerprint(8, "air"), fingerprint(8))
    }

    #[test]
    fn no_command_or_one_of_the_bin_is_left_to_the_bin() {
        assert_eq!(parsed(""), None);
        assert_eq!(parsed("--library"), None);
        assert_eq!(parsed("-psn_0_12345"), None);
    }

    #[test]
    fn the_commands_read_as_what_they_ask() {
        assert_eq!(parsed("key"), Some(Cli::Ask(Command::Key)));
        assert_eq!(parsed("relay"), Some(Cli::Relay));
        assert_eq!(parsed("--help"), Some(Cli::Help));
        assert_eq!(
            parsed(&format!("trust {} --replace", air_key())),
            Some(Cli::Ask(Command::Trust {
                key: air_key(),
                at: None,
                replace: true,
            }))
        );
        assert_eq!(
            parsed("pair --ssh able-tei"),
            Some(Cli::Ask(Command::PairOverSsh {
                host: Host::from_claim("able-tei").expect("a valid host"),
                replace: false,
            }))
        );
    }

    #[test]
    fn a_fingerprint_typed_in_groups_with_a_name_is_a_key() {
        let groups =
            "0808 0808 0808 0808 0808 0808 0808 0808 0808 0808 0808 0808 0808 0808 0808 0808";
        let arguments: Vec<String> = format!("{groups} --name air")
            .split_whitespace()
            .map(str::to_owned)
            .collect();

        let Cli::Ask(Command::Trust { key, .. }) = trust(&arguments, &mut io::empty()) else {
            panic!("a key");
        };

        assert_eq!(key.fingerprint, fingerprint(8));
        assert_eq!(key.name.as_str(), "air");
    }

    #[test]
    fn a_dash_reads_the_key_from_the_input() {
        let line = format!("{}\n", air_key());

        let cli = trust(&["-".to_owned()], &mut line.as_bytes());

        assert_eq!(
            cli,
            Cli::Ask(Command::Trust {
                key: air_key(),
                at: None,
                replace: false,
            })
        );
    }

    #[test]
    fn a_command_said_wrong_says_what_is_wrong() {
        for line in [
            "key now",
            "trust",
            "trust 482913",
            "trust --name",
            "pair",
            "pair --ssh",
            "pair --ssh -oProxyCommand=x",
            "pair able-tei",
        ] {
            assert!(
                matches!(parsed(line), Some(Cli::Wrong(_))),
                "{line} is wrong"
            );
        }
    }
}
