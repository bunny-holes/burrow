//! Remote Desktop to the computers on the desk (#133): each computer that can have it says whether it is on, and turns
//! it on when a paired one asks. Burrow never turns it on by itself.
//!
//! While a paired connection stands, a computer reads its own settings every `EVERY` and says so when they changed.

use std::time::Duration;

use burrow_domain::{ComputerId, RemoteDesktopStatus, Timestamp};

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
}

impl RemoteDesktopWatch {
    pub(crate) fn new() -> Self {
        Self {
            exists: false,
            due: None,
            status: None,
            asked_by: Vec::new(),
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
    for connection in paired(state) {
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
    let Some(sender) = state.connections.fingerprint_on(connection) else {
        return;
    };
    let name = name_of(state, sender).to_owned();
    if !pairing::is_paired(state, sender) {
        tracing::warn!(%name, "a computer not paired with this one asked to turn on Remote Desktop: left out");
        return;
    }
    if !state.remote_desktop.exists {
        tracing::warn!(%name, "asked to turn on Remote Desktop, which this system does not have: left out");
        return;
    }
    tracing::info!(%name, "turning on Remote Desktop to this computer, as it asked");
    let waiting = &mut state.remote_desktop.asked_by;
    if waiting.is_empty() {
        effects.push(Effect::TurnOnRemoteDesktop);
    }
    if !waiting.contains(&connection) {
        waiting.push(connection);
    }
}

/// What this computer's settings say after it tried to turn Remote Desktop on: the answer to whoever asked.
pub(crate) fn tried(state: &mut State, status: RemoteDesktopStatus, effects: &mut Vec<Effect>) {
    checked(state, status, effects);
    let asked_by = std::mem::take(&mut state.remote_desktop.asked_by);
    for connection in paired(state) {
        if asked_by.contains(&connection) {
            effects.push(Effect::Send {
                connection,
                message: Message::TriedRemoteDesktop(status),
            });
        }
    }
}

/// The user asked to turn on Remote Desktop to `computer`: only where it said it is off.
pub(crate) fn turn_on(
    state: &mut State,
    computer: &ComputerId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let name = name_of_id(state, computer).to_owned();
    let Some(connection) = state.connections.turn_on_remote_desktop(computer) else {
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

/// What the computer at the other end says of itself.
pub(crate) fn heard(
    state: &mut State,
    connection: ConnectionId,
    status: RemoteDesktopStatus,
) -> Changed {
    if state.connections.report_remote_desktop(connection, status) {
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
    let Some(fingerprint) = state
        .connections
        .remote_desktop_answered(connection, status)
    else {
        return Changed::No;
    };
    tracing::info!(name = %name_of(state, fingerprint), ?status, "it tried to turn on Remote Desktop");
    if status != RemoteDesktopStatus::On
        && let Some(computer) = state.computer_on_desk(fingerprint).cloned()
    {
        state.show_toast(Toast::RemoteDesktopNotOn(computer));
    }
    Changed::Yes
}

/// Whether a paired computer is there to hear of this one's settings.
fn is_watched(state: &State) -> bool {
    matches!(state.phase, Phase::Sharing { .. }) && paired(state).next().is_some()
}

fn paired(state: &State) -> impl Iterator<Item = ConnectionId> + '_ {
    state
        .connections
        .peers()
        .filter(|(_, peer)| pairing::is_paired(state, *peer))
        .map(|(connection, _)| connection)
}
