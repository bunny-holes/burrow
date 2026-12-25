//! Connections over Tailscale (#185): a paired computer that is not nearby is linked to this one through the Tailscale
//! already on both, from wherever the two are. Burrow contains none and asks none for anything: it dials the address
//! the other computer told while the two were connected.
//!
//! They are kept apart from the connections nearby (`State::connections`), as they mean something else. What two
//! computers say nearby is about the desks in sight: where they stand, who is in control, what was copied. Over
//! Tailscale nobody sees the other screen, and the other desk in sight may be another place's, so none of that is said
//! here and none of it is heard. Each says that it trusts the other (`Message::Trusts`), and from then on the two are
//! paired on the connection, as `Connections` has it: Remote Desktop goes over it, and where each answers.
//!
//! Only a computer that is trusted already is linked. Pairing takes a code read off a screen nearby. One that this
//! computer does not trust, or no more, hears so when it says that it trusts this one, and is let go of.
//!
//! A computer is dialed here while no connection to it stands or is on its way nearby. Whoever comes back to the network
//! dials at once, so an address that does not answer is tried again only now and then.

use std::net::SocketAddr;
use std::time::Duration;

use burrow_domain::{
    ComputerId, Fingerprint, Tailscale, TailscaleWay, Timestamp, Whereabouts, is_of_tailscale,
};

use crate::connections::{Arrival, Connections, Standing};
use crate::dialing::Dialing;
use crate::effect::Effect;
use crate::logged::{Short, name_of, name_of_id};
use crate::port::transport::{ConnectionId, Direction, Message};
use crate::snapshot::{ListeningStatus, Reach};
use crate::state::{Phase, State};
use crate::update::{Changed, STEADY, record_key_exchange};
use crate::{pairing, places, remote_desktop};

/// How long a computer that answered at none of its addresses is left alone.
const PAUSE: Duration = Duration::from_secs(60);

/// How long the computers nearby have, once this one is at a place, to be heard before the others are dialed here.
const HEAD_START: Duration = Duration::from_secs(3);

/// How long a connection to a computer this one does not trust stands: enough for the two to say so.
const PATIENCE: Duration = Duration::from_secs(3);

/// How many of those stand at once. Anybody on the same Tailscale network can open one.
const STRANGERS: usize = 8;

/// What the core knows of Tailscale: how it is here, and what goes over it.
pub(crate) struct OverTailscale {
    /// How it is on this computer. None until it was told, and for good on a system that does not say.
    pub(crate) here: Option<Tailscale>,
    /// Whether it was ever on while the app runs.
    was_on: bool,
    /// What stands, at most one to each computer.
    pub(crate) connections: Connections,
    dialing: Dialing,
    /// The connections to computers this one does not trust, and when each is let go of.
    leaving: Vec<(ConnectionId, Timestamp)>,
}

impl OverTailscale {
    pub(crate) fn new() -> Self {
        Self {
            here: None,
            was_on: false,
            connections: Connections::new(),
            dialing: Dialing::new(PAUSE),
            leaving: Vec::new(),
        }
    }

    /// Lets go of what stood: the transport stopped, and tells no more of it.
    pub(crate) fn forget_connections(&mut self) {
        *self = Self {
            here: self.here,
            was_on: self.was_on,
            ..Self::new()
        };
    }
}

/// Whether this computer takes and makes connections over Tailscale: sharing is on, Tailscale is on, and it is known
/// which network this computer is on. At no place it does too: that is what it is for.
pub(crate) fn is_open(state: &State) -> bool {
    matches!(state.phase, Phase::Sharing { .. })
        && state.tailscale.here.is_some_and(Tailscale::is_on)
        && !matches!(state.places.whereabouts(), Whereabouts::Between { .. })
}

/// Whether a connection to `address` goes over Tailscale. Where it was never on, the address is some other computer's, on
/// a network that uses the same range. Until that is known it is taken for Tailscale's, and so is one that is told of
/// right after it went off: over a connection taken for one nearby, the two would speak of their desks.
pub(crate) fn goes_over(state: &State, address: SocketAddr) -> bool {
    let tailscale = &state.tailscale;
    is_of_tailscale(address.ip()) && (tailscale.was_on || tailscale.here.is_none())
}

/// How the Tailscale on this computer is now. At no place it is all this computer is on the network for, so there it goes
/// on and off the network with it.
pub(crate) fn told(
    state: &mut State,
    now: Timestamp,
    here: Tailscale,
    effects: &mut Vec<Effect>,
) -> Changed {
    if state.tailscale.here == Some(here) {
        return Changed::No;
    }
    // Its addresses say which computer this is, and stay out of the log.
    tracing::info!(on = here.is_on(), "how the Tailscale on this computer is");
    let was_on = state.tailscale.here.is_some_and(Tailscale::is_on);
    let has_a_desk = places::has_a_desk(state);
    if was_on && !here.is_on() {
        if has_a_desk {
            close_all(state, effects);
        } else {
            places::close(state, now, effects);
        }
    }
    state.tailscale.here = Some(here);
    state.tailscale.was_on |= here.is_on();
    if here.is_on() && !was_on && !has_a_desk {
        places::open(state, now, effects);
    } else {
        for connection in pairing::paired(state) {
            tell_way(state, connection, effects);
        }
    }
    Changed::Yes
}

/// Nothing goes over it any more, though each end would learn that only once the connections went quiet.
fn close_all(state: &mut State, effects: &mut Vec<Effect>) {
    let standing = state.tailscale.connections.peers();
    effects.extend(standing.map(|(connection, _)| Effect::CloseConnection(connection)));
    state.tailscale.forget_connections();
}

/// After every message: lets go of whom this computer does not trust and of what stands twice, and dials whom it can
/// reach here alone.
pub(crate) fn watch(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    let leaving = &mut state.tailscale.leaving;
    for (connection, _) in leaving.extract_if(.., |(_, at)| *at <= now) {
        if state.tailscale.connections.close(connection).is_some() {
            effects.push(Effect::CloseConnection(connection));
        }
    }
    while let Some(connection) = stands_twice(state) {
        tracing::info!("it is connected nearby, so its connection over Tailscale is let go of");
        let _ = state.tailscale.connections.close(connection);
        effects.push(Effect::CloseConnection(connection));
    }
    while let Some((computer, way)) = to_dial(state, now) {
        let name = name_of_id(state, &computer).to_owned();
        let dialing = &mut state.tailscale.dialing;
        let Some(address) = dialing.start(computer, way.addresses_to_dial()) else {
            return;
        };
        tracing::info!(%name, "dialing over Tailscale");
        effects.push(Effect::Connect(address));
    }
}

/// When there is something to let go of, or somebody to dial.
pub(crate) fn wake_at(state: &State) -> Option<Timestamp> {
    let leaving = state.tailscale.leaving.iter().map(|(_, at)| *at);
    let dials = wanted(state).map(|(_, _, at)| at);
    leaving.chain(dials).min()
}

/// A connection this computer dialed to one that is connected nearby by now. Only the end that dialed it lets go of it:
/// it knows that the one nearby is new, while the other end may still hold one from before the two were apart.
fn stands_twice(state: &State) -> Option<ConnectionId> {
    let mut standing = state.tailscale.connections.iter();
    standing
        .find(|kept| {
            let nearby = state.connections.connection_to(kept.peer.fingerprint);
            kept.direction == Direction::Dialed && nearby.is_some()
        })
        .map(|kept| kept.id)
}

fn to_dial(state: &State, now: Timestamp) -> Option<(ComputerId, TailscaleWay)> {
    let mut wanted = wanted(state);
    let (computer, way, _) = wanted.find(|(_, _, at)| *at <= now)?;
    Some((computer.clone(), way))
}

/// The computers that are reached over Tailscale or not at all, and when each is dialed.
fn wanted(state: &State) -> impl Iterator<Item = (&ComputerId, TailscaleWay, Timestamp)> {
    let begins = begins(state);
    let is_connected = |id: &ComputerId| {
        state.connections.is_connected_to(id) || state.tailscale.connections.is_connected_to(id)
    };
    let is_dialed =
        |id: &ComputerId| state.dialing.is_dialing(id) || state.tailscale.dialing.is_dialing(id);
    state.places.ways().filter_map(move |kept| {
        let begins = begins?;
        let id = &kept.computer;
        if is_connected(id) || is_dialed(id) || !pairing::trusts(state, id) {
            return None;
        }
        let rests = state.tailscale.dialing.rests_until(id);
        Some((
            id,
            kept.way,
            rests.map_or(begins, |rests| rests.max(begins)),
        ))
    })
}

/// When this computer begins to dial over Tailscale. None while it cannot, as it needs the port it listens on for that.
fn begins(state: &State) -> Option<Timestamp> {
    let Phase::Sharing { since } = state.phase else {
        return None;
    };
    if !is_open(state) || !matches!(state.listening, ListeningStatus::On(_)) {
        return None;
    }
    Some(if places::has_a_desk(state) {
        since + HEAD_START
    } else {
        since
    })
}

/// A connection over Tailscale stood.
pub(crate) fn connected(
    state: &mut State,
    standing: Standing,
    effects: &mut Vec<Effect>,
) -> Changed {
    let (id, peer, direction, address, now) = (
        standing.id,
        standing.peer,
        standing.direction,
        standing.address,
        standing.since,
    );
    if direction == Direction::Dialed {
        state.tailscale.dialing.reached(address);
    }
    let is_trusted = pairing::trusts(state, &ComputerId::from_fingerprint(peer.fingerprint));
    let is_one_too_many = !is_trusted && state.tailscale.leaving.len() >= STRANGERS;
    if is_one_too_many || !is_open(state) {
        tracing::info!(fingerprint = %Short(peer.fingerprint), "a connection over Tailscale was not taken");
        effects.push(Effect::CloseConnection(id));
        return Changed::No;
    }
    let arrived = state
        .tailscale
        .connections
        .arrive(state.this_fingerprint, standing);
    match arrived {
        Arrival::Kept => {}
        Arrival::Replaces(before) => effects.push(Effect::CloseConnection(before.id)),
        Arrival::Surplus => {
            effects.push(Effect::CloseConnection(id));
            return Changed::No;
        }
    }
    record_key_exchange(state, peer, direction, address);
    if is_trusted {
        effects.push(Effect::Send {
            connection: id,
            message: Message::Trusts,
        });
    } else {
        tracing::info!(fingerprint = %Short(peer.fingerprint), "it is not paired with this computer: only one nearby can be");
        state.tailscale.leaving.push((id, now + PATIENCE));
    }
    Changed::Yes
}

/// A connection closed. None when it is not one over Tailscale.
pub(crate) fn closed(state: &mut State, now: Timestamp, id: ConnectionId) -> Option<Changed> {
    let ended = state.tailscale.connections.close(id)?;
    state
        .tailscale
        .leaving
        .retain(|(leaving, _)| *leaving != id);
    let seconds = now.since(ended.since).as_secs();
    tracing::info!(name = %name_of(state, ended.fingerprint), seconds, "the connection over Tailscale closed");
    if now.since(ended.since) < STEADY {
        // It may close again right after it stood.
        let computer = ComputerId::from_fingerprint(ended.fingerprint);
        state.tailscale.dialing.pause(computer, now);
    }
    Some(Changed::Yes)
}

/// Dialing `address`, one of Tailscale's, reached no Burrow.
pub(crate) fn unreachable(
    state: &mut State,
    now: Timestamp,
    address: SocketAddr,
    reason: &str,
    effects: &mut Vec<Effect>,
) {
    let Some(computer) = state.tailscale.dialing.computer_at(address).cloned() else {
        return;
    };
    let name = name_of_id(state, &computer).to_owned();
    tracing::info!(%name, reason, "dialing over Tailscale reached no Burrow");
    if state.tailscale.connections.is_connected_to(&computer) {
        // It dialed this one meanwhile.
        state.tailscale.dialing.forget(&computer);
    } else if let Some(next) = state.tailscale.dialing.missed(address, now) {
        effects.push(Effect::Connect(next));
    }
}

/// The computer at the other end of a connection over Tailscale said `message`.
pub(crate) fn received(
    state: &mut State,
    now: Timestamp,
    connection: ConnectionId,
    fingerprint: Fingerprint,
    message: &Message,
    effects: &mut Vec<Effect>,
) -> Changed {
    match *message {
        Message::Trusts => trusted_by(state, connection, fingerprint, effects),
        Message::Unpair => pairing::received_unpair(state, now, fingerprint, effects),
        Message::AnswersAt(way) => learn(state, connection, way, effects),
        Message::RemoteDesktop(status) => remote_desktop::heard(state, connection, status),
        Message::TurnOnRemoteDesktop => {
            remote_desktop::asked(state, connection, effects);
            Changed::No
        }
        Message::TriedRemoteDesktop(status) => remote_desktop::answered(state, connection, status),
        Message::OpenRemoteDesktop => {
            remote_desktop::asked_to_open(state, connection, effects);
            Changed::No
        }
        Message::RemoteDesktopShows(certificate) => {
            remote_desktop::shown(state, connection, certificate)
        }
        Message::Enter { .. }
        | Message::Input(_)
        | Message::ReachedEdge { .. }
        | Message::Leave
        | Message::Access(_)
        | Message::Probe(_)
        | Message::Progress { .. }
        | Message::Pair { .. }
        | Message::Accepted
        | Message::Taken { .. }
        | Message::Decline => {
            tracing::warn!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint),
                "it speaks of its desk over Tailscale, where nothing is shared: left out");
            Changed::No
        }
    }
}

/// It trusts this computer. When this one trusts it too, the two are paired on the connection, and each says what goes
/// over it.
fn trusted_by(
    state: &mut State,
    connection: ConnectionId,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> Changed {
    if !pairing::trusts(state, &ComputerId::from_fingerprint(fingerprint)) {
        tracing::info!(fingerprint = %Short(fingerprint), "it trusts this computer, which does not trust it: told so");
        effects.push(Effect::Send {
            connection,
            message: Message::Unpair,
        });
        return Changed::No;
    }
    if !state.tailscale.connections.pair(fingerprint) {
        return Changed::No;
    }
    tracing::info!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint), "linked over Tailscale");
    remote_desktop::tell(state, connection, effects);
    tell_way(state, connection, effects);
    Changed::Yes
}

/// This computer trusts `id` no more. The connection to it stands for a moment longer, so that it hears of that.
pub(crate) fn trust_no_more(state: &mut State, now: Timestamp, id: &ComputerId) {
    state.tailscale.dialing.forget(id);
    let Some((connection, fingerprint)) = state
        .tailscale
        .connections
        .standing_to(id)
        .map(|standing| (standing.id, standing.peer.fingerprint))
    else {
        return;
    };
    state.tailscale.connections.unpair(fingerprint);
    state.tailscale.leaving.push((connection, now + PATIENCE));
}

/// Tells a computer just paired, on this connection, where this one answers over Tailscale, so that it finds this one
/// when the two are apart. Nothing while this one does not answer there.
pub(crate) fn tell_way(state: &State, connection: ConnectionId, effects: &mut Vec<Effect>) {
    if let (Some(Tailscale::On(addresses)), &ListeningStatus::On(port)) =
        (state.tailscale.here, &state.listening)
    {
        let way = TailscaleWay { addresses, port };
        effects.push(Effect::Send {
            connection,
            message: Message::AnswersAt(way),
        });
    }
}

/// The computer at the other end of `connection`, nearby or not, said where it answers over Tailscale. Only a paired one
/// is heard.
pub(crate) fn learn(
    state: &mut State,
    connection: ConnectionId,
    way: TailscaleWay,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(fingerprint) = pairing::paired_on(state, connection) else {
        tracing::warn!(
            ?connection,
            "a computer not paired with this one said where it answers: left out"
        );
        return Changed::No;
    };
    if !state
        .places
        .learn_way(&ComputerId::from_fingerprint(fingerprint), way)
    {
        return Changed::No;
    }
    tracing::info!(name = %name_of(state, fingerprint), "it said where it answers over Tailscale");
    places::keep(state, effects);
    Changed::Yes
}

/// How a paired computer that is not connected nearby is reached.
pub(crate) fn reach(state: &State, id: &ComputerId) -> Reach {
    let standing = state.tailscale.connections.standing_to(id);
    if let Some(linked) = standing.filter(|kept| kept.paired) {
        return Reach::Tailscale {
            round_trip: linked.round_trips.back().copied(),
        };
    }
    if is_open(state) && state.places.way_to(id).is_some() {
        Reach::Silent
    } else {
        Reach::OutOfReach
    }
}
