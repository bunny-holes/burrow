//! The Burrow of another computer, reached through a way in the user already has: SSH, with the user's own config,
//! keys and known hosts (#73). Through it two computers swap keys and trust each other without a code.

use std::fmt;

use burrow_domain::{Cell, ComputerKey};
use serde::{Deserialize, Serialize};

use super::Sink;

/// A host as SSH takes it: a `Host` of the user's SSH config, a host name or an address, maybe with `user@`. It never
/// starts with `-`, so SSH cannot take it for an option, and it has no spaces or control characters.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Host(String);

/// Read back only as `from_claim` takes it: what is read may come from another process.
impl TryFrom<String> for Host {
    type Error = &'static str;

    fn try_from(claim: String) -> Result<Self, Self::Error> {
        Self::from_claim(&claim).ok_or("not a host SSH takes")
    }
}

impl From<Host> for String {
    fn from(host: Host) -> Self {
        host.0
    }
}

impl Host {
    const MAX_LEN: usize = 255;

    /// A host as typed or read from a file, or `None` when SSH could take it for something else.
    pub fn from_claim(claim: &str) -> Option<Self> {
        let fits = (1..=Self::MAX_LEN).contains(&claim.len())
            && !claim.starts_with('-')
            && claim.chars().all(|c| !c.is_whitespace() && !c.is_control());
        fits.then(|| Self(claim.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// What the Burrow at `host` says its key is. Brought over SSH, whose host key the user's SSH checked.
    KeyHeard {
        host: Host,
        key: Result<ComputerKey, Error>,
    },
    /// Whether the Burrow at `host` trusts this computer now.
    Introduced {
        host: Host,
        result: Result<(), Error>,
    },
}

/// What went wrong on the way to the other Burrow. The words are for the user: the adapter keeps them short.
#[derive(Clone, PartialEq, Eq, Debug, thiserror::Error, Serialize, Deserialize)]
pub enum Error {
    /// This computer has no `ssh` command.
    #[error("this computer has no ssh command")]
    NoSsh,
    /// SSH could not sign in without asking, reach the host or check its key. What it said last.
    #[error("ssh could not sign in without asking: {0}")]
    SignIn(String),
    /// SSH signed in, but the other computer has no `burrow` command.
    #[error("the other computer has no burrow command")]
    NoBurrow,
    /// Burrow is not running on the other computer.
    #[error("Burrow is not running on the other computer")]
    NotRunning,
    /// The Burrow there said no, and why.
    #[error("{0}")]
    Refused(String),
    #[error("{0}")]
    Failed(String),
}

pub trait Remote: Send {
    /// The hosts the user named in their SSH config, patterns left out. Empty when there is none.
    fn hosts(&mut self) -> Vec<Host>;

    /// Asks the Burrow at `host` for its key. Returns at once; `KeyHeard` follows.
    fn fetch_key(&mut self, host: &Host, sink: Sink<Event>);

    /// Asks the Burrow at `host` to trust this computer's `key`. `at` is where this desk has that computer when this
    /// one arranges the two. `replace` says a computer of the same name and system on that desk is this one under an
    /// old key. Returns at once; `Introduced` follows.
    fn introduce(
        &mut self,
        host: &Host,
        key: &ComputerKey,
        at: Option<Cell>,
        replace: bool,
        sink: Sink<Event>,
    );
}

#[cfg(test)]
mod tests {
    use super::Host;

    #[test]
    fn a_host_is_what_ssh_cannot_take_for_anything_else() {
        for host in [
            "able-tei",
            "me@studio.local",
            "100.89.155.43",
            "[fe80::1%en0]",
        ] {
            assert_eq!(
                Host::from_claim(host).map(|h| h.to_string()),
                Some(host.into())
            );
        }
        for host in [
            "",
            "-oProxyCommand=x",
            "two words",
            "tab\there",
            "new\nline",
            &"a".repeat(256),
        ] {
            assert_eq!(Host::from_claim(host), None, "{host:?}");
        }
    }
}
