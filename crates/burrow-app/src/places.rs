//! Where this computer is, and what that opens and closes (#135). Which place it is at follows from the network it is
//! on, and the person says which networks belong to which place.
//!
//! At a place this computer is told to others nearby, takes their connections and shares with the paired ones on the
//! place's desk. Outside of every place it does none of that: nobody on the network there is told of it, and none of
//! their connections is taken. So a computer that has this one on its desk sees it offline, which is the truth on both
//! desks. Nothing is shared, nobody is asked for a code, and no card promises that the pointer can cross. What it does
//! take there is what comes over Tailscale (`tailscale`): a way to the paired computers for Remote Desktop, on which
//! nothing is shared either. While the network is not known this computer is off it altogether.
//!
//! Forgetting a network or a place never ends a pairing. Trust is the pairing's (`pairing::trusts`), not a desk's.

use burrow_domain::{
    KeptPlaces, Mark, NetworkId, PlaceId, PlaceName, Places, PortRange, Timestamp, Whereabouts,
};

use crate::connections::Connections;
use crate::control;
use crate::dialing::{Dialing, PAUSE_NEARBY};
use crate::effect::Effect;
use crate::pairing;
use crate::port::transport::Callers;
use crate::port::{network, store};
use crate::snapshot::{DiscoveryStatus, ListeningStatus};
use crate::state::{Phase, State};
use crate::tailscale;
use crate::update::Changed;

/// Whether this computer is at a place, so that others can be put on a desk beside it.
pub(crate) fn has_a_desk(state: &State) -> bool {
    matches!(state.places.whereabouts(), Whereabouts::At { .. })
}

/// Whether this computer is told to others nearby and shares with them: sharing is on, and it is at a place.
pub(crate) fn is_open(state: &State) -> bool {
    matches!(state.phase, Phase::Sharing { .. }) && has_a_desk(state)
}

/// Whose connections this computer takes. None while it is off the network.
pub(crate) fn callers(state: &State) -> Option<Callers> {
    if is_open(state) {
        Some(Callers::Everyone)
    } else if tailscale::is_open(state) {
        Some(Callers::OverTailscale)
    } else {
        None
    }
}

/// Goes on the network as far as this computer may: it listens, and at a place it is told to computers nearby once it
/// does. Every one of them answers at once, as after a start, so for a moment none of that is news.
pub(crate) fn open(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    let Some(callers) = callers(state) else {
        return;
    };
    state.phase = Phase::Sharing { since: now };
    // A network that was made a place was one to listen on over Tailscale. Listening anew ends what stood so far.
    state.tailscale.forget_connections();
    state.listening = ListeningStatus::Off;
    // Computers nearby dial the port mDNS tells, so this computer is told only once it listens.
    let ports = PortRange::AUTO;
    effects.push(Effect::Listen { ports, callers });
    if callers == Callers::Everyone {
        tracing::info!("watching the clipboard");
        effects.push(Effect::StartClipboard);
    }
}

/// Goes off the network. Stopping the ports sends no more events (no `Closed`, no `Gone`), so the core lets go of what
/// stood on them itself. The desk stays: it is what the user placed, not what the network showed. The last clipboard is a
/// past transfer, so it stays visible too.
pub(crate) fn close(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    let Some(callers) = callers(state) else {
        return;
    };
    let shares = callers == Callers::Everyone;
    if shares {
        // While the connections still stand, so that the other computer hears it.
        control::let_go(state, now, effects);
        effects.push(Effect::StopDiscovery);
    }
    effects.push(Effect::StopListening);
    if shares {
        effects.push(Effect::StopClipboard);
    }
    state.connections = Connections::new();
    state.tailscale.forget_connections();
    state.asks.clear();
    state.dialing = Dialing::new(PAUSE_NEARBY);
    state.shelf.forget_heard();
    // Whoever dropped off a moment ago did so because this computer is leaving.
    state.news.drop_held();
    state.listening = ListeningStatus::Off;
    state.discovery = DiscoveryStatus::Off;
}

/// Ends what this computer had going at a place it is leaving. A computer placed there that still waits for its code
/// comes off the desk: nobody has vouched for it, and the connection its code belonged to is gone.
fn leave(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    close(state, now, effects);
    for waiting in std::mem::take(&mut state.waiting) {
        state.places.take_off(&waiting.computer);
    }
    state.unsettled.clear();
}

/// The places as an earlier start kept them. They are read before the network is told, so none is open yet.
pub(crate) fn recalled(state: &mut State, kept: Result<KeptPlaces, store::Error>) -> Changed {
    match kept {
        Ok(kept) => {
            state.places = Places::restore(state.this_computer.clone(), kept);
            tracing::info!(
                places = state.places.iter().count(),
                "recalled the kept places"
            );
            Changed::Yes
        }
        Err(error) => {
            tracing::warn!(
                %error,
                "the kept places could not be read, so this start has none, and the next change to one replaces the kept ones"
            );
            Changed::No
        }
    }
}

/// Keeps the places for the next start, which trusts every computer it finds in them. So a computer that still waits for
/// its code is left out.
pub(crate) fn keep(state: &State, effects: &mut Vec<Effect>) {
    let kept = state
        .places
        .keep(|computer| !pairing::waits(state, computer));
    effects.push(Effect::KeepPlaces(kept));
}

/// The network went away or changed.
pub(crate) fn network_left(
    state: &mut State,
    now: Timestamp,
    effects: &mut Vec<Effect>,
) -> Changed {
    if matches!(state.places.whereabouts(), Whereabouts::Between { .. }) {
        return Changed::No;
    }
    tracing::info!("the network changed: nothing is shared until it is known which one this is");
    leave(state, now, effects);
    state.places.leave();
    Changed::Yes
}

/// This computer is on `network` now: the desk of its place opens by itself.
pub(crate) fn network_settled(
    state: &mut State,
    now: Timestamp,
    network: Option<NetworkId>,
    effects: &mut Vec<Effect>,
) -> Changed {
    let before = state.places.whereabouts();
    let known = !matches!(before, Whereabouts::Between { .. });
    if known && before.network() == network {
        return Changed::No;
    }
    leave(state, now, effects);
    if state.places.arrive(network) {
        keep(state, effects);
    }
    log_where(state);
    open(state, now, effects);
    Changed::Yes
}

/// Without the network this computer is at no place, so it shares nothing. But a system that never says which one it is
/// on has one network for all: there the person has one place and one desk, as before there were places.
pub(crate) fn network_failed(
    state: &mut State,
    now: Timestamp,
    error: &network::Error,
    effects: &mut Vec<Effect>,
) -> Changed {
    match error {
        network::Error::Unsupported => {
            tracing::info!("{error}, so every network is the same one here");
            network_settled(state, now, Some(NetworkId::UNTOLD), effects)
        }
        network::Error::Failed(_) => {
            tracing::warn!(%error, "nothing is shared");
            network_settled(state, now, None, effects)
        }
    }
}

fn log_where(state: &State) {
    match (state.places.whereabouts(), state.places.here()) {
        (Whereabouts::At { .. }, Some(place)) => {
            tracing::info!(
                place = %place.name(),
                computers = place.desk().others().count(),
                "at a place: its desk is open"
            );
        }
        (Whereabouts::Outside { network: None }, _) => {
            tracing::info!("outside: on no network that can be known again, so nothing is shared");
        }
        _ => tracing::info!("outside: this network belongs to no place, so nothing is shared"),
    }
}

/// The user said the network this computer is on is a new place. What they answered for is checked again here: the network
/// may have changed since, and then it is not this one they trust.
pub(crate) fn make(
    state: &mut State,
    now: Timestamp,
    network: NetworkId,
    name: PlaceName,
    mark: Mark,
    effects: &mut Vec<Effect>,
) -> Changed {
    if !state.places.make(network, name, mark) {
        tracing::info!(
            "no place was made: this computer is not outside on that network, or the name or the mark is taken"
        );
        return Changed::No;
    }
    came_to_a_place(state, now, effects)
}

/// The user said the network this computer is on belongs to a place they have.
pub(crate) fn join(
    state: &mut State,
    now: Timestamp,
    network: NetworkId,
    place: PlaceId,
    effects: &mut Vec<Effect>,
) -> Changed {
    if !state.places.join(network, place) {
        tracing::info!(
            "the network was not added: this computer is not outside on it, or there is no such place"
        );
        return Changed::No;
    }
    came_to_a_place(state, now, effects)
}

fn came_to_a_place(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    keep(state, effects);
    log_where(state);
    open(state, now, effects);
    Changed::Yes
}

/// The user said the network this computer is on is not the place it opened: sharing here stops at once.
pub(crate) fn forget_network(
    state: &mut State,
    now: Timestamp,
    network: NetworkId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Whereabouts::At { network: on, .. } = state.places.whereabouts() else {
        return Changed::No;
    };
    if on != network {
        tracing::info!("the network was not forgotten: this computer is on another one by now");
        return Changed::No;
    }
    leave(state, now, effects);
    state.places.forget_network(network);
    keep(state, effects);
    log_where(state);
    open(state, now, effects);
    Changed::Yes
}

/// The user gave a place a name and a mark.
pub(crate) fn rename(
    state: &mut State,
    place: PlaceId,
    name: PlaceName,
    mark: Mark,
    effects: &mut Vec<Effect>,
) -> Changed {
    if !state.places.rename(place, name, mark) {
        tracing::info!(
            "the place was not renamed: there is no such place, or another has the name or the mark"
        );
        return Changed::No;
    }
    keep(state, effects);
    Changed::Yes
}

/// The user deleted a place. Its desk and its networks go; the computers that stand on no other desk stay paired without
/// one. When this computer is at it, sharing here stops.
pub(crate) fn forget(
    state: &mut State,
    now: Timestamp,
    place: PlaceId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let whereabouts = state.places.whereabouts();
    if matches!(whereabouts, Whereabouts::Between { .. }) || state.places.find(place).is_none() {
        return Changed::No;
    }
    let is_here = whereabouts.place() == Some(place);
    if is_here {
        leave(state, now, effects);
    }
    let waiting = &state.waiting;
    state.places.forget(place, |computer| {
        !waiting.iter().any(|waiting| &waiting.computer == computer)
    });
    tracing::info!("a place was forgotten; the computers on its desk stay paired");
    keep(state, effects);
    if is_here {
        open(state, now, effects);
    }
    Changed::Yes
}
