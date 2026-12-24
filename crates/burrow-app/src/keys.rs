//! Pairing without the code (#73): trusting a computer by its key, which the user pasted or gave in a terminal, and
//! swapping keys with another computer's Burrow over SSH. It ends as the code does: each computer has the other on its
//! desk, one of them arranges the two, and the connection pairs them once it stands. Every decision about it is made
//! here; the rules it shares with the code are `pairing`'s.
//!
//! A key is the fingerprint of a computer's public key, in full. Trusting it puts that computer on the desk, which is
//! what trust is (`PLAN.md` §1), and a connection counts as that computer's only when TLS proves that very fingerprint.
//! So a computer that only claims a name or an id gets nothing, and a key that SSH brings back is trusted only when it
//! is the key of the computer the pairing started from.
//!
//! Who arranges the two follows from who trusted whom first. A key the user gave by hand is placed beside this computer,
//! and this computer arranges it, unless that computer asks to pair already: then its question is answered, as the code
//! would. If both computers were given each other's key before they met, both arrange, and the smaller fingerprint
//! does once they connect (`pairing`). Over SSH the computer that runs `ssh` arranges, and tells the other where.

use burrow_domain::{
    Arranger, Cell, ClipboardText, Computer, ComputerKey, ComputerName, Contents, Os, Timestamp,
};

use crate::effect::Effect;
use crate::logged::Short;
use crate::pairing;
use crate::places;
use crate::port::commands::{Answer, Command, CommandId, Refusal, Trusted};
use crate::port::remote::{self, Host};
use crate::snapshot::Toast;
use crate::state::State;
use crate::update::{Changed, dial};

/// A pairing over SSH while it runs.
pub(crate) struct Introducing {
    pub(crate) host: Host,
    /// The computer on the desk it started from, whose key the Burrow at the host must have. None from a terminal.
    card: Option<Computer>,
    replace: bool,
    /// The terminal that waits for the end, when it started from one.
    command: Option<CommandId>,
    step: Step,
}

enum Step {
    FetchingKey,
    /// This desk trusts `0` now; the Burrow at the host is asked to trust this computer.
    Introducing(Computer),
}

/// The host of the user's SSH config with this computer's name, in any case, or with its first label: a computer that
/// calls itself `studio.local` is `Host studio` in a config. None when no host has it, so nothing is guessed.
pub(crate) fn ssh_host_for(state: &State, computer: &Computer) -> Option<Host> {
    let name = computer.name.as_str();
    let first_label = name.split('.').next().unwrap_or(name);
    state
        .ssh_hosts
        .iter()
        .find(|host| {
            host.as_str().eq_ignore_ascii_case(name)
                || host.as_str().eq_ignore_ascii_case(first_label)
        })
        .cloned()
}

/// This computer's key, to pass on.
fn this_key(state: &State) -> ComputerKey {
    ComputerKey::of(&state.this_computer, state.this_fingerprint)
}

/// A command from a terminal, answered at once but for a pairing over SSH, which is answered when it ends.
pub(crate) fn command(
    state: &mut State,
    now: Timestamp,
    command: CommandId,
    asked: Command,
    effects: &mut Vec<Effect>,
) -> Changed {
    match asked {
        Command::Show => {
            tracing::info!("Burrow was opened again: the desk window comes forward");
            effects.push(Effect::BringForward);
            effects.push(Effect::Answer {
                command,
                answer: Answer::Shown,
            });
            Changed::No
        }
        Command::Key => {
            tracing::info!("a terminal asked for this computer's key");
            effects.push(Effect::Answer {
                command,
                answer: Answer::Key(this_key(state)),
            });
            Changed::No
        }
        Command::Trust { key, at, replace } => {
            tracing::info!(name = %key.name, fingerprint = %Short(key.fingerprint), "a terminal asks to trust a key");
            let (answer, changed) = match trust(state, now, &key, at, replace, effects) {
                Ok((computer, how)) => (Answer::Trusted { computer, how }, Changed::Yes),
                Err(refusal) => (Answer::Refused(refusal), Changed::No),
            };
            effects.push(Effect::Answer { command, answer });
            changed
        }
        Command::PairOverSsh { host, replace } => {
            start(state, host, None, replace, Some(command), effects)
        }
    }
}

/// Trusts the computer whose key this is: it is answered when it asks to pair, shown where it arranges the two when it
/// said so (`at`), and otherwise placed beside this computer. `replace` takes the computer of the same name and system
/// off the desk first, as the user said it is this one under an old key. What it is on the desk as, and how it got
/// there.
pub(crate) fn trust(
    state: &mut State,
    now: Timestamp,
    key: &ComputerKey,
    at: Option<Cell>,
    replace: bool,
    effects: &mut Vec<Effect>,
) -> Result<(Computer, Trusted), Refusal> {
    if key.fingerprint == state.this_fingerprint {
        tracing::info!("not trusted: the key is this computer's own");
        return Err(Refusal::OwnKey);
    }
    if !places::has_a_desk(state) {
        tracing::info!("not trusted: outside of every place there is no desk to put a computer on");
        return Err(Refusal::Outside);
    }
    let computer = named(state, key);
    if replace
        && let Some(old) =
            pairing::namesake(state, &computer).map(|placed| placed.computer.id.clone())
    {
        pairing::replace(state, now, &computer, &old, effects);
        places::keep(state, effects);
    }
    if let Some(placed) = state.places.desk().find(&computer.id).cloned() {
        if pairing::waits(state, &computer.id) {
            tracing::info!(name = %placed.computer.name, "its key is trusted, so it needs no code here");
            pairing::key_given(state, &computer.id, effects);
            return Ok((placed.computer, Trusted::Placed(placed.cell)));
        }
        tracing::info!(name = %placed.computer.name, "its key is trusted already: it is on the desk");
        return Ok((placed.computer, Trusted::AlreadyOnDesk));
    }
    // Trusting a key is the user's word that they want it, even when they set it aside on the shelf.
    state.shelf.restore(&computer.id);
    let trusted = if let Some(asking) = state
        .asks
        .iter()
        .position(|ask| ask.fingerprint == key.fingerprint)
    {
        let computer = state.asks[asking].computer.clone();
        let cell = pairing::accept_by_key(state, asking, effects).ok_or(Refusal::DeskFull)?;
        (computer, Trusted::Followed(cell))
    } else if let Some(asked) = at {
        let Some(followed) = state.places.follow(computer.clone(), asked.mirrored()) else {
            tracing::info!(name = %computer.name, "not trusted: no cell of the desk is free");
            return Err(Refusal::DeskFull);
        };
        let cell = pairing::stands(&followed);
        tracing::info!(name = %computer.name, column = cell.column(), row = cell.row(),
            "its key is trusted: shown where it has this computer, mirrored, as it arranges the two");
        places::keep(state, effects);
        // Said only when a connection to it stands; once one does, it is said again on greeting.
        let _ = pairing::answer(
            state,
            key.fingerprint,
            &computer.id,
            asked,
            &followed,
            effects,
        );
        (computer, Trusted::Followed(cell))
    } else {
        let Some(cell) = state.places.place_beside(computer.clone()) else {
            tracing::info!(name = %computer.name, "not trusted: no cell of the desk is free");
            return Err(Refusal::DeskFull);
        };
        tracing::info!(name = %computer.name, column = cell.column(), row = cell.row(),
            "its key is trusted: placed beside this computer, which arranges the two");
        pairing::key_given(state, &computer.id, effects);
        (computer, Trusted::Placed(cell))
    };
    dial(state, &trusted.0.id, effects);
    Ok(trusted)
}

/// The computer a key is of. A fingerprint alone names none, so the name and system it is heard nearby with stand in.
fn named(state: &State, key: &ComputerKey) -> Computer {
    let computer = key.computer();
    if key.name != ComputerName::unnamed() || key.os != Os::Other {
        return computer;
    }
    state
        .shelf
        .heard()
        .iter()
        .find(|nearby| nearby.computer.id == computer.id)
        .map_or(computer, |nearby| nearby.computer.clone())
}

/// The user asked for this computer's key, to paste on another.
pub(crate) fn copy_key(state: &mut State, effects: &mut Vec<Effect>) -> Changed {
    let line = this_key(state).to_string();
    let text = ClipboardText::new(line).expect("a key line is far below the clipboard limit");
    tracing::info!("this computer's key goes on the clipboard");
    effects.push(Effect::WriteClipboard(Contents::Text(text)));
    state.show_toast(Toast::KeyCopied);
    Changed::Yes
}

/// The user pasted text to trust a key: a key is asked about first, anything else is said to be no key.
pub(crate) fn pasted(state: &mut State, key: Option<ComputerKey>) -> Changed {
    let Some(key) = key else {
        tracing::info!("the pasted text holds no key");
        state.show_toast(Toast::NotAKey);
        return Changed::Yes;
    };
    if key.fingerprint == state.this_fingerprint {
        state.show_toast(Toast::Refused(Refusal::OwnKey));
        return Changed::Yes;
    }
    if !places::has_a_desk(state) {
        state.show_toast(Toast::Refused(Refusal::Outside));
        return Changed::Yes;
    }
    let id = key.computer().id;
    let on_desk = state.places.desk().find(&id);
    if let Some(placed) = on_desk.filter(|_| !pairing::waits(state, &id)) {
        let computer = placed.computer.clone();
        state.show_toast(Toast::Trusted {
            computer,
            how: Trusted::AlreadyOnDesk,
        });
        return Changed::Yes;
    }
    let key = ComputerKey::of(&named(state, &key), key.fingerprint);
    tracing::info!(name = %key.name, fingerprint = %Short(key.fingerprint), "a key was pasted: asking the user before it is trusted");
    state.pasted = Some(key);
    Changed::Yes
}

/// The user said yes to the key they pasted. When the window said it takes the place of a computer of the same name,
/// it does.
pub(crate) fn trust_pasted(
    state: &mut State,
    now: Timestamp,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(key) = state.pasted.take() else {
        return Changed::No;
    };
    let replace = pairing::namesake(state, &key.computer()).is_some();
    let toast = match trust(state, now, &key, None, replace, effects) {
        Ok((computer, how)) => Toast::Trusted { computer, how },
        Err(refusal) => Toast::Refused(refusal),
    };
    state.show_toast(toast);
    Changed::Yes
}

/// The user said no to the key they pasted.
pub(crate) fn forget_pasted(state: &mut State) -> Changed {
    if state.pasted.take().is_some() {
        Changed::Yes
    } else {
        Changed::No
    }
}

/// The user asked to pair with a computer on the desk over SSH, through the host of their config with its name.
pub(crate) fn pair_over_ssh(
    state: &mut State,
    computer: &burrow_domain::ComputerId,
    replace: bool,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(card) = state
        .places
        .desk()
        .find(computer)
        .map(|placed| placed.computer.clone())
    else {
        return Changed::No;
    };
    let Some(host) = ssh_host_for(state, &card) else {
        tracing::info!(name = %card.name, "not paired over SSH: no host of the SSH config has its name");
        state.show_toast(Toast::Refused(Refusal::NoHost { card: card.name }));
        return Changed::Yes;
    };
    start(state, host, Some(card), replace, None, effects)
}

fn start(
    state: &mut State,
    host: Host,
    card: Option<Computer>,
    replace: bool,
    command: Option<CommandId>,
    effects: &mut Vec<Effect>,
) -> Changed {
    if !places::has_a_desk(state) {
        tracing::info!(%host, "not paired over SSH: outside of every place there is no desk to put it on");
        return report(state, command, Err(Refusal::Outside), effects);
    }
    if let Some(running) = &state.introducing {
        tracing::info!(%host, running = %running.host, "not paired over SSH: one pairing over SSH runs already");
        let refusal = Refusal::Busy {
            host: running.host.clone(),
        };
        return report(state, command, Err(refusal), effects);
    }
    tracing::info!(%host, "pairing over SSH: asking the Burrow there for its key");
    effects.push(Effect::FetchRemoteKey(host.clone()));
    state.introducing = Some(Introducing {
        host,
        card,
        replace,
        command,
        step: Step::FetchingKey,
    });
    Changed::Yes
}

/// The Burrow at `host` said its key over SSH. Trusted when it is the key of the computer the pairing started from, and
/// then that Burrow is asked to trust this computer.
pub(crate) fn remote_key_heard(
    state: &mut State,
    now: Timestamp,
    host: &Host,
    key: Result<ComputerKey, remote::Error>,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(introducing) = state
        .introducing
        .take_if(|running| running.host == *host && matches!(running.step, Step::FetchingKey))
    else {
        return Changed::No;
    };
    let trusted = key
        .map_err(|error| Refusal::Remote {
            host: host.clone(),
            error,
            trusted_here: None,
        })
        .and_then(|key| the_cards(state, &introducing, key))
        .and_then(|key| trust(state, now, &key, None, introducing.replace, effects));
    let computer = match trusted {
        Ok((computer, _)) => computer,
        Err(refusal) => return report(state, introducing.command, Err(refusal), effects),
    };
    // Told where only when this computer arranges the two; otherwise the other one does, and keeps its own cell.
    let at = state
        .places
        .desk()
        .find(&computer.id)
        .filter(|placed| placed.arranger == Arranger::ThisComputer)
        .map(|placed| placed.cell);
    tracing::info!(%host, name = %computer.name, "its key is trusted here: asking the Burrow there to trust this computer");
    effects.push(Effect::Introduce {
        host: host.clone(),
        key: this_key(state),
        at,
        replace: introducing.replace,
    });
    state.introducing = Some(Introducing {
        step: Step::Introducing(computer),
        ..introducing
    });
    Changed::Yes
}

/// The key SSH brought back, when it can be trusted for this pairing: not this computer's own, and the key of the
/// computer the pairing started from, as the network claims it. A different key means SSH reached another computer
/// than the card, so nothing is trusted.
fn the_cards(
    state: &State,
    introducing: &Introducing,
    key: ComputerKey,
) -> Result<ComputerKey, Refusal> {
    let host = &introducing.host;
    if key.fingerprint == state.this_fingerprint {
        tracing::info!(%host, "not paired over SSH: it reached this computer");
        return Err(Refusal::ReachedItself { host: host.clone() });
    }
    match &introducing.card {
        Some(card) if !card.id.is_fingerprint(key.fingerprint) => {
            tracing::warn!(%host, name = %card.name, fingerprint = %Short(key.fingerprint),
                "not paired over SSH: the Burrow there has another key than the computer it started from, so nothing is trusted");
            Err(Refusal::NotTheCard {
                host: host.clone(),
                card: card.name.clone(),
            })
        }
        // The card's name and system are what the network said; the key's are what the computer said over SSH.
        Some(_) | None => Ok(key),
    }
}

/// Whether the Burrow at `host` trusts this computer now: the end of a pairing over SSH.
pub(crate) fn introduced(
    state: &mut State,
    host: &Host,
    result: Result<(), remote::Error>,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(Introducing {
        command,
        step: Step::Introducing(computer),
        ..
    }) = state
        .introducing
        .take_if(|running| running.host == *host && matches!(running.step, Step::Introducing(_)))
    else {
        return Changed::No;
    };
    let ended = match result {
        Ok(()) => {
            tracing::info!(%host, name = %computer.name, "paired over SSH: each computer trusts the other");
            Ok(computer)
        }
        Err(error) => {
            tracing::info!(%host, name = %computer.name, %error, "trusted here, but the Burrow there did not trust this computer");
            Err(Refusal::Remote {
                host: host.clone(),
                error,
                trusted_here: Some(computer),
            })
        }
    };
    report(
        state,
        command,
        ended.map(|computer| (computer, host.clone())),
        effects,
    )
}

/// How a pairing over SSH ended, said to the terminal that asked for it, or in a toast when the window did.
fn report(
    state: &mut State,
    command: Option<CommandId>,
    ended: Result<(Computer, Host), Refusal>,
    effects: &mut Vec<Effect>,
) -> Changed {
    if let Some(command) = command {
        let answer = match ended {
            Ok((computer, host)) => Answer::PairedOverSsh { computer, host },
            Err(refusal) => Answer::Refused(refusal),
        };
        effects.push(Effect::Answer { command, answer });
        return Changed::Yes;
    }
    let toast = match ended {
        Ok((computer, host)) => Toast::PairedOverSsh { computer, host },
        Err(refusal) => Toast::Refused(refusal),
    };
    state.show_toast(toast);
    Changed::Yes
}

#[cfg(test)]
mod tests {
    use super::*;
    use burrow_domain::{ComputerId, Fingerprint};

    fn state_with_hosts(hosts: &[&str]) -> State {
        let fingerprint = Fingerprint::from_sha256([1; 32]);
        let mut state = State::new(
            Computer {
                id: ComputerId::from_fingerprint(fingerprint),
                name: ComputerName::from_claim("studio").expect("a test name is valid"),
                os: Os::Mac,
            },
            fingerprint,
        );
        state.ssh_hosts = hosts
            .iter()
            .map(|host| Host::from_claim(host).expect("a test host is valid"))
            .collect();
        state
    }

    fn computer(name: &str) -> Computer {
        Computer {
            id: ComputerId::from_fingerprint(Fingerprint::from_sha256([2; 32])),
            name: ComputerName::from_claim(name).expect("a test name is valid"),
            os: Os::Windows,
        }
    }

    #[test]
    fn a_host_has_the_computers_name_in_any_case_or_its_first_label() {
        let state = state_with_hosts(&["able", "ABLE-TEI", "studio"]);
        let host = |name: &str| ssh_host_for(&state, &computer(name)).map(|host| host.to_string());

        assert_eq!(host("able-tei").as_deref(), Some("ABLE-TEI"));
        assert_eq!(host("able.local").as_deref(), Some("able"));
        assert_eq!(host("Studio").as_deref(), Some("studio"));
        assert_eq!(host("desk-pc"), None, "no host is guessed");
        assert_eq!(
            host("able-tei-wsl"),
            None,
            "a host whose name only starts the computer's is another"
        );
    }

    #[test]
    fn copying_the_key_puts_this_computers_key_line_on_the_clipboard() {
        let mut state = state_with_hosts(&[]);
        let mut effects = Vec::new();

        assert_eq!(copy_key(&mut state, &mut effects), Changed::Yes);

        let [Effect::WriteClipboard(Contents::Text(text))] = effects.as_slice() else {
            panic!("one clipboard write, not {effects:?}");
        };
        assert_eq!(
            ComputerKey::parse(text.as_str()),
            Ok(this_key(&state)),
            "the line reads back as this computer's key"
        );
        assert!(matches!(
            state.toast.map(|shown| shown.toast),
            Some(Toast::KeyCopied)
        ));
    }

    #[test]
    fn an_unnamed_key_takes_the_name_it_is_heard_nearby_with() {
        let mut state = state_with_hosts(&[]);
        let pc = computer("desk-pc");
        let _ = state.shelf.hear(burrow_domain::Nearby {
            computer: pc.clone(),
            addresses: Vec::new(),
        });
        let bare = ComputerKey::parse(pc.id.as_str()).expect("a fingerprint alone is a key");

        assert_eq!(named(&state, &bare), pc);
    }

    #[test]
    fn this_computers_own_key_is_never_trusted() {
        let mut state = state_with_hosts(&[]);
        let own = this_key(&state);
        let mut effects = Vec::new();

        assert_eq!(
            trust(
                &mut state,
                Timestamp::default(),
                &own,
                None,
                false,
                &mut effects
            ),
            Err(Refusal::OwnKey)
        );
        assert_eq!(effects, []);
    }
}
