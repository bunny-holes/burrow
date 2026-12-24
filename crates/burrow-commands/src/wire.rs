//! The lines a terminal and the running app trade: one request, one answer, each a line of JSON. The same lines cross
//! SSH, where `burrow relay` passes them between the SSH session and the Burrow running there, so nothing a key holds
//! is ever on a command line or seen by a shell. Before its answer, a terminal that asked to pair over SSH may be told to
//! pass such a line on itself, and says what came back.

use burrow_app::port::commands::{Answer, Command};
use burrow_app::port::remote::{self, Host};
use burrow_domain::{Cell, ComputerKey};
use serde::{Deserialize, Serialize};

use crate::words;

/// The version of these lines. A Burrow that reads another answers that it does not understand.
pub const VERSION: u32 = 1;

/// The longest line either side reads; a key line is far shorter.
pub const MAX_LINE: usize = 4096;

#[derive(Serialize, Deserialize, Debug)]
struct Request {
    burrow: u32,
    #[serde(flatten)]
    ask: Ask,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "ask", rename_all = "kebab-case")]
enum Ask {
    Show,
    Key,
    Trust {
        key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[u8; 2]>,
        #[serde(default, skip_serializing_if = "is_false")]
        replace: bool,
    },
    PairSsh {
        host: String,
        #[serde(default, skip_serializing_if = "is_false")]
        replace: bool,
    },
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_false(value: &bool) -> bool {
    !value
}

/// What the running app, or `burrow relay` on its behalf, answers.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Reply {
    /// The key line of the computer that answers.
    Key(String),
    /// What was done, as a sentence for the user.
    Done(String),
    /// Why it was not done, as a sentence for the user.
    Refused(String),
    /// Only `burrow relay` says it: no Burrow runs for this user on its computer.
    Absent(String),
}

/// What the running app says to a terminal that waits.
#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(untagged)]
pub(crate) enum ToTerminal {
    /// A request line, without its newline, for the Burrow at the host the terminal asked to pair with. The terminal
    /// runs `ssh` there and says what came back.
    PassOn {
        #[serde(rename = "pass-on")]
        line: String,
    },
    /// The answer, after which the terminal waits no more.
    Answer(Reply),
}

/// What a terminal says once it passed a line on.
#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
pub(crate) struct CameBack {
    #[serde(rename = "came-back")]
    pub(crate) answer: Result<Reply, remote::Error>,
}

/// The line that asks `command`, with its newline.
pub fn request_line(command: &Command) -> String {
    let ask = match command {
        Command::Show => Ask::Show,
        Command::Key => Ask::Key,
        Command::Trust { key, at, replace } => Ask::Trust {
            key: key.to_string(),
            at: at.map(|cell| [cell.column(), cell.row()]),
            replace: *replace,
        },
        Command::PairOverSsh { host, replace } => Ask::PairSsh {
            host: host.to_string(),
            replace: *replace,
        },
    };
    line(&Request {
        burrow: VERSION,
        ask,
    })
}

/// The command a request line asks for, or the reply that says why it cannot be read.
pub fn read_request(line: &str) -> Result<Command, Reply> {
    let version = serde_json::from_str::<serde_json::Value>(line)
        .ok()
        .and_then(|value| value.get("burrow").and_then(serde_json::Value::as_u64));
    if version.is_some_and(|version| version != u64::from(VERSION)) {
        return Err(Reply::Refused(words::OTHER_VERSION.to_owned()));
    }
    let request: Request =
        serde_json::from_str(line).map_err(|_| Reply::Refused(words::NOT_UNDERSTOOD.to_owned()))?;
    match request.ask {
        Ask::Show => Ok(Command::Show),
        Ask::Key => Ok(Command::Key),
        Ask::Trust { key, at, replace } => {
            let key = ComputerKey::parse(&key)
                .map_err(|_| Reply::Refused(words::NOT_A_KEY.to_owned()))?;
            let at = match at {
                Some([column, row]) => Some(
                    Cell::new(column, row)
                        .ok_or_else(|| Reply::Refused(words::NOT_UNDERSTOOD.to_owned()))?,
                ),
                None => None,
            };
            Ok(Command::Trust { key, at, replace })
        }
        Ask::PairSsh { host, replace } => {
            let host = Host::from_claim(&host)
                .ok_or_else(|| Reply::Refused(words::NOT_A_HOST.to_owned()))?;
            Ok(Command::PairOverSsh { host, replace })
        }
    }
}

impl Reply {
    /// The reply that carries `answer` to a terminal or to the other Burrow.
    pub fn to_answer(answer: &Answer) -> Self {
        match answer {
            Answer::Key(key) => Self::Key(key.to_string()),
            Answer::Refused(refusal) => Self::Refused(words::refusal(refusal)),
            done => Self::Done(words::done(done)),
        }
    }

    /// This reply as a line, with its newline.
    pub fn line(&self) -> String {
        line(self)
    }

    /// The reply a line says, or `None` when it is not one.
    pub fn read(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim_end()).ok()
    }
}

impl ToTerminal {
    pub(crate) fn line(&self) -> String {
        line(self)
    }

    pub(crate) fn read(line: &str) -> Option<Self> {
        serde_json::from_str(line).ok()
    }
}

impl CameBack {
    pub(crate) fn line(&self) -> String {
        line(self)
    }

    pub(crate) fn read(line: &str) -> Option<Self> {
        serde_json::from_str(line).ok()
    }
}

fn line(value: &impl Serialize) -> String {
    // A request or reply has only strings, numbers and booleans, which always serialize.
    let mut line = serde_json::to_string(value).unwrap_or_default();
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both ends are of one build, unlike the lines that cross SSH, so these are pinned only here.
    #[test]
    fn an_errand_and_what_came_back_of_it_are_lines_of_their_own() {
        let errand = ToTerminal::PassOn {
            line: request_line(&Command::Key).trim_end().to_owned(),
        };
        let answer = ToTerminal::Answer(Reply::Done("Paired.".into()));
        let failed = CameBack {
            answer: Err(remote::Error::SignIn("Permission denied.".into())),
        };

        assert_eq!(
            [errand.line(), answer.line(), failed.line()].concat(),
            concat!(
                r#"{"pass-on":"{\"burrow\":1,\"ask\":\"key\"}"}"#,
                "\n",
                r#"{"done":"Paired."}"#,
                "\n",
                r#"{"came-back":{"Err":{"SignIn":"Permission denied."}}}"#,
                "\n",
            )
        );
        assert_eq!(ToTerminal::read(&errand.line()), Some(errand));
        assert_eq!(ToTerminal::read(&answer.line()), Some(answer));
        assert_eq!(CameBack::read(&failed.line()), Some(failed));
        assert_eq!(ToTerminal::read("not json"), None);
    }
}
