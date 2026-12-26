//! Remote Desktop to the paired computers (#133), on the desk or over Tailscale (#185): each computer that can have it says
//! whether it is on, turns it on when a paired one asks, and says how to know it when a paired one connects (#130). Burrow
//! never turns it on by itself.
//!
//! While a paired connection stands, a computer reads its own settings every `EVERY` and says so when they changed.

use std::time::Duration;

use burrow_domain::{CertificateDigest, ComputerId, RemoteDesktopStatus, Timestamp};

use crate::logged::{name_of, name_of_id, short_id};
use crate::pairing;
use crate::port::transport::{ConnectionId, Message};
use crate::snapshot::Toast;
use crate::state::Phase;
use crate::{Changed, Effect, State};

/// How often this computer reads its own settings: a change made in them is seen on the other desks after about this.
const EVERY: Duration = Duration::from_secs(10);

/// What the core knows of Remote Desktop to this computer.
pub(crate) struct RemoteDesktopWatch {
    /// Whether this system can have it at all. Without it nothing is ever read or changed.
    exists: bool,
    /// When the settings are read next, while a paired computer hears of them.
    due: Option<Timestamp>,
    /// What was last read, and said to every paired computer.
    status: Option<RemoteDesktopStatus>,
    /// The computers that asked to turn it on and wait for the answer. While there is one, it is being turned on.
    asked_by: Vec<ConnectionId>,
    /// The computers that connect next and wait to hear what certificate they will be shown. While there is one, it is
    /// being read.
    opened_by: Vec<ConnectionId>,
}

impl RemoteDesktopWatch {
    pub(crate) fn new() -> Self {
        Self {
            exists: false,
            due: None,
            status: None,
            asked_by: Vec::new(),
            opened_by: Vec::new(),
        }
    }

    /// This system can have Remote Desktop: the core reads it from now on.
    pub(crate) fn exists(&mut self) {
        self.exists = true;
    }

    pub(crate) fn wake_at(&self) -> Option<Timestamp> {
        self.due
    }
}

/// After every message: reads this computer's settings when that is due, and forgets them once no paired computer is
/// left to hear of them.
pub(crate) fn watch(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    if !state.remote_desktop.exists {
        return;
    }
    if !is_watched(state) {
        state.remote_desktop.due = None;
        state.remote_desktop.status = None;
        state.remote_desktop.asked_by.clear();
        state.remote_desktop.opened_by.clear();
        return;
    }
    if state.remote_desktop.due.is_none_or(|due| now >= due) {
        effects.push(Effect::CheckRemoteDesktop);
        state.remote_desktop.due = Some(now + EVERY);
    }
}

/// What this computer's settings say now. Every paired computer hears a change.
pub(crate) fn checked(state: &mut State, status: RemoteDesktopStatus, effects: &mut Vec<Effect>) {
    if !is_watched(state) || state.remote_desktop.status == Some(status) {
        return;
    }
    tracing::info!(?status, "Remote Desktop to this computer");
    state.remote_desktop.status = Some(status);
    for connection in pairing::paired(state) {
        tell(state, connection, effects);
    }
}

/// Says to a computer just paired what is known of this one.
pub(crate) fn tell(state: &State, connection: ConnectionId, effects: &mut Vec<Effect>) {
    if let Some(status) = state.remote_desktop.status {
        effects.push(Effect::Send {
            connection,
            message: Message::RemoteDesktop(status),
        });
    }
}

/// A computer asks this one to turn Remote Desktop on. Only a paired one is heard.
pub(crate) fn asked(state: &mut State, connection: ConnectionId, effects: &mut Vec<Effect>) {
    if let Some(name) = may_ask(state, connection) {
        tracing::info!(%name, "turning on Remote Desktop to this computer, as it asked");
        let waiting = &mut state.remote_desktop.asked_by;
        wait(waiting, connection, Effect::TurnOnRemoteDesktop, effects);
    }
}

/// A computer connects to this one's Remote Desktop next, and asks how to know it. Only a paired one is heard.
pub(crate) fn asked_to_open(
    state: &mut State,
    connection: ConnectionId,
    effects: &mut Vec<Effect>,
) {
    if let Some(name) = may_ask(state, connection) {
        tracing::info!(%name, "it opens Remote Desktop to this computer");
        let waiting = &mut state.remote_desktop.opened_by;
        let read = Effect::ReadRemoteDesktopCertificate;
        wait(waiting, connection, read, effects);
    }
}

/// The name of the computer at the other end, when it may ask something of Remote Desktop to this one.
fn may_ask(state: &State, connection: ConnectionId) -> Option<String> {
    let Some(sender) = pairing::paired_on(state, connection) else {
        tracing::warn!(
            ?connection,
            "a computer not paired with this one asked for Remote Desktop: left out"
        );
        return None;
    };
    let name = name_of(state, sender).to_owned();
    if !state.remote_desktop.exists {
        tracing::warn!(%name, "asked for Remote Desktop, which this system does not have: left out");
        return None;
    }
    Some(name)
}

/// Adds `connection` to those who wait for what `work` finds. The first starts it.
fn wait(
    waiting: &mut Vec<ConnectionId>,
    connection: ConnectionId,
    work: Effect,
    effects: &mut Vec<Effect>,
) {
    if waiting.is_empty() {
        effects.push(work);
    }
    if !waiting.contains(&connection) {
        waiting.push(connection);
    }
}

/// What this computer's settings say after it tried to turn Remote Desktop on: the answer to whoever asked.
pub(crate) fn tried(state: &mut State, status: RemoteDesktopStatus, effects: &mut Vec<Effect>) {
    checked(state, status, effects);
    let asked_by = std::mem::take(&mut state.remote_desktop.asked_by);
    answer(
        state,
        &asked_by,
        &Message::TriedRemoteDesktop(status),
        effects,
    );
}

/// The certificate that Remote Desktop to this computer shows: the answer to whoever connects next.
pub(crate) fn shows(
    state: &mut State,
    certificate: Option<CertificateDigest>,
    effects: &mut Vec<Effect>,
) {
    if certificate.is_none() {
        tracing::warn!("Remote Desktop to this computer shows no certificate");
    }
    let opened_by = std::mem::take(&mut state.remote_desktop.opened_by);
    let answered = Message::RemoteDesktopShows(certificate);
    answer(state, &opened_by, &answered, effects);
}

/// Sends `message` to those who `waited` for it and are still there and paired.
fn answer(state: &State, waited: &[ConnectionId], message: &Message, effects: &mut Vec<Effect>) {
    let still_there = pairing::paired(state).filter(|connection| waited.contains(connection));
    effects.extend(still_there.map(|connection| Effect::Send {
        connection,
        message: message.clone(),
    }));
}

/// The user asked to turn on Remote Desktop to `computer`: only where it said it is off.
pub(crate) fn turn_on(
    state: &mut State,
    computer: &ComputerId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let name = name_of_id(state, computer).to_owned();
    let nearby = state.connections.turn_on_remote_desktop(computer);
    let linked = &mut state.tailscale.connections;
    let Some(connection) = nearby.or_else(|| linked.turn_on_remote_desktop(computer)) else {
        tracing::info!(%name, id = %short_id(computer), "Remote Desktop is not turned on there: it is not known to be off");
        return Changed::No;
    };
    tracing::info!(%name, "asking it to turn on Remote Desktop");
    effects.push(Effect::Send {
        connection,
        message: Message::TurnOnRemoteDesktop,
    });
    Changed::Yes
}

/// The user opens Remote Desktop to `computer`, which said it is on. It is asked each time, since its system makes a new
/// certificate now and then.
pub(crate) fn open(state: &mut State, computer: &ComputerId, effects: &mut Vec<Effect>) -> Changed {
    let name = name_of_id(state, computer).to_owned();
    let nearby = state.connections.open_remote_desktop(computer);
    let linked = &mut state.tailscale.connections;
    let Some(connection) = nearby.or_else(|| linked.open_remote_desktop(computer)) else {
        tracing::info!(%name, id = %short_id(computer), "Remote Desktop is not opened there: it is not known to be on, or is being asked");
        return Changed::No;
    };
    tracing::info!(%name, "opening Remote Desktop to it: asking what it shows");
    effects.push(Effect::Send {
        connection,
        message: Message::OpenRemoteDesktop,
    });
    Changed::Yes
}

/// The other computer's answer to `open`.
pub(crate) fn shown(
    state: &mut State,
    connection: ConnectionId,
    certificate: Option<CertificateDigest>,
) -> Changed {
    let connections = state.connections_with(connection);
    let Some(fingerprint) = connections.remote_desktop_shown(connection, certificate) else {
        return Changed::No;
    };
    let is_read = certificate.is_some();
    tracing::info!(name = %name_of(state, fingerprint), is_read, "it said what its Remote Desktop shows");
    Changed::Yes
}

/// What the computer at the other end says of itself.
pub(crate) fn heard(
    state: &mut State,
    connection: ConnectionId,
    status: RemoteDesktopStatus,
) -> Changed {
    let connections = state.connections_with(connection);
    if connections.report_remote_desktop(connection, status) {
        Changed::Yes
    } else {
        Changed::No
    }
}

/// The other computer's answer to `turn_on`. The user is told only when it did not turn on: the desk shows that it is.
pub(crate) fn answered(
    state: &mut State,
    connection: ConnectionId,
    status: RemoteDesktopStatus,
) -> Changed {
    let connections = state.connections_with(connection);
    let Some(fingerprint) = connections.remote_desktop_answered(connection, status) else {
        return Changed::No;
    };
    tracing::info!(name = %name_of(state, fingerprint), ?status, "it tried to turn on Remote Desktop");
    if status != RemoteDesktopStatus::On
        && let Some(computer) = pairing::known(state, fingerprint)
    {
        state.show_toast(Toast::RemoteDesktopNotOn(computer));
    }
    Changed::Yes
}

/// Whether a paired computer is there to hear of this one's settings.
fn is_watched(state: &State) -> bool {
    matches!(state.phase, Phase::Sharing { .. }) && pairing::paired(state).next().is_some()
}
