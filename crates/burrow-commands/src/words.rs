//! What a terminal prints for each answer. The window says the same things in its own words (`burrow-ui`).

use burrow_app::port::commands::{Answer, Refusal, Trusted};
use burrow_app::port::remote::{self, Host};
use burrow_domain::Cell;

pub(crate) const NOT_UNDERSTOOD: &str =
    "Burrow did not understand that request. Use the same version of Burrow on both computers.";
pub(crate) const OTHER_VERSION: &str =
    "That request is from another version of Burrow. Use the same version on both computers.";
pub(crate) const NOT_A_KEY: &str =
    "That is not a Burrow key. Copy it whole: `burrow key` prints it.";
pub(crate) const NOT_A_HOST: &str = "That is not a host SSH can take.";
#[cfg(not(windows))]
pub(crate) const NOT_RUNNING: &str = "Burrow is not running for this user. Open Burrow first.";
#[cfg(windows)]
pub(crate) const NOT_RUNNING: &str = "Burrow's service is not running on this computer. To install and start it, run `burrow service install` in a terminal opened as administrator.";

/// The sentence for an answer that did what was asked.
pub(crate) fn done(answer: &Answer) -> String {
    match answer {
        Answer::Shown => "Burrow is open, and its window comes forward.".to_owned(),
        Answer::Key(key) => key.to_string(),
        Answer::Trusted { computer, how } => {
            let name = computer.name.as_str();
            match how {
                Trusted::Placed(cell) => format!(
                    "{name} is trusted, at {} of this desk. It pairs once {name} trusts this computer too.",
                    cell_words(*cell)
                ),
                Trusted::Followed(cell) => format!(
                    "{name} is trusted, at {} of this desk, where {name} puts it.",
                    cell_words(*cell)
                ),
                Trusted::AlreadyOnDesk => format!("{name} is on this desk already."),
            }
        }
        Answer::PairedOverSsh { computer, host } => format!(
            "{} and this computer trust each other now, through SSH to {host}. They pair when they connect.",
            computer.name.as_str()
        ),
        Answer::Refused(refusal) => refusal_words(refusal),
    }
}

/// The sentence for an answer that refused.
pub(crate) fn refusal(refusal: &Refusal) -> String {
    refusal_words(refusal)
}

fn refusal_words(refusal: &Refusal) -> String {
    match refusal {
        Refusal::OwnKey => {
            "That is this computer's own key. Trust it on the other computer.".to_owned()
        }
        Refusal::Outside => {
            "This computer is at no place, so it has no desk to put another on. Open Burrow and make this network a place."
                .to_owned()
        }
        Refusal::DeskFull => "The desk is full. Take a computer off it first.".to_owned(),
        Refusal::Busy { host } => {
            format!("Burrow is pairing over SSH with {host} already. Try again when that ends.")
        }
        Refusal::ReachedItself { host } => {
            format!("SSH to {host} reached this computer itself. Nothing was trusted.")
        }
        Refusal::NotTheCard { host, card } => format!(
            "The Burrow at {host} has another key than {} on the network. Nothing was trusted.",
            card.as_str()
        ),
        Refusal::NoHost { card } => format!(
            "No Host in the SSH config is named {}. Run `burrow pair --ssh <host>` with the host to reach it.",
            card.as_str()
        ),
        Refusal::Remote {
            host,
            error,
            trusted_here,
        } => {
            let why = remote_words(host, error);
            match trusted_here {
                Some(computer) => format!(
                    "{why} {} is trusted here; trust this computer on it too: `burrow key` here, then `burrow trust` there.",
                    computer.name.as_str()
                ),
                None => format!("{why} Nothing was trusted."),
            }
        }
    }
}

fn remote_words(host: &Host, error: &remote::Error) -> String {
    match error {
        remote::Error::NoSsh => "This computer has no ssh command.".to_owned(),
        remote::Error::SignIn(said) => format!(
            "SSH could not sign in to {host} without asking ({}). Run `ssh {host}` once in a terminal, then try again.",
            said.trim_end_matches('.')
        ),
        remote::Error::NoBurrow => format!("{host} has no burrow command on its PATH."),
        remote::Error::NotRunning => {
            format!("Burrow is not running on {host}. Open it there first.")
        }
        remote::Error::Refused(said) => format!("Burrow on {host} said: {said}"),
        remote::Error::Failed(said) => {
            format!("SSH to {host} failed: {}.", said.trim_end_matches('.'))
        }
    }
}

/// A cell as a person counts it: columns from the left, rows from the top, from 1.
fn cell_words(cell: Cell) -> String {
    format!("column {}, row {}", cell.column() + 1, cell.row() + 1)
}
