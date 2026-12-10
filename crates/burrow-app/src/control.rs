//! Who is in control of the mouse and keyboard: where the pointer goes when it crosses an edge, whose input is put in,
//! and which edges are worth watching. A decision about input is made here and nowhere else.
//!
//! These run for every pointer event, so none of them allocates: computers are told apart by fingerprint, and an id is
//! compared with one in place (`ComputerId::is_fingerprint`).

use burrow_domain::{ComputerId, Edge, Fingerprint, Input};

use crate::effect::Effect;
use crate::port::transport::{ConnectionId, Message};
use crate::state::{Control, Phase, State};

/// The pointer crossed `edge` of this computer's screen and is captured.
pub(crate) fn crossed(state: &mut State, edge: Edge, effects: &mut Vec<Effect>) {
    match state.control {
        Control::Here => cross_toward_neighbour(state, edge, effects),
        Control::Receiving { from } => {
            effects.push(Effect::ReleaseCapture);
            tell(state, from, Message::ReachedEdge { edge }, effects);
        }
        Control::Sending { .. } => {}
    }
}

/// An edge is captured only when the computer beyond it is watched for, so a capture that comes anyway is given back.
fn cross_toward_neighbour(state: &mut State, edge: Edge, effects: &mut Vec<Effect>) {
    let Some(to) = connected_neighbour(state, &state.this_computer.id, edge) else {
        tracing::debug!(
            ?edge,
            "crossed an edge with no connected computer beyond it"
        );
        effects.push(Effect::ReleaseCapture);
        return;
    };
    tell(
        state,
        to,
        Message::Enter {
            edge: edge.opposite(),
        },
        effects,
    );
    set_control(state, Control::Sending { to });
}

/// What the user did while the pointer and keyboard are captured. Only a computer the pointer was sent to hears it.
pub(crate) fn captured(state: &State, input: Input, effects: &mut Vec<Effect>) {
    if let Control::Sending { to } = state.control {
        tell(state, to, Message::Input(input), effects);
    }
}

/// The user took the pointer and keyboard back with the release keys: capture has ended already.
pub(crate) fn capture_released(state: &mut State, effects: &mut Vec<Effect>) {
    if let Control::Sending { to } = state.control {
        tell(state, to, Message::Leave, effects);
        set_control(state, Control::Here);
    }
}

/// What a computer said on a connection. It is believed only as far as the desk trusts it.
pub(crate) fn received(
    state: &mut State,
    connection: ConnectionId,
    message: Message,
    effects: &mut Vec<Effect>,
) {
    let Some(sender) = state.connections.fingerprint_on(connection) else {
        return;
    };
    match message {
        Message::Enter { .. } => entered(state, sender, effects),
        Message::Input(input) => {
            if state.control == (Control::Receiving { from: sender }) {
                effects.push(Effect::Emulate(input));
            }
        }
        Message::Leave => {
            if state.control == (Control::Receiving { from: sender }) {
                effects.push(Effect::ReleaseEmulated);
                set_control(state, Control::Here);
            }
        }
        Message::ReachedEdge { edge } => reached_edge(state, sender, edge, effects),
    }
}

/// Only a computer the user placed on the desk may take control: a connection alone is not trusted (`PLAN.md` §0). Where
/// along the edge it came in does not matter: the pointer goes on from this computer's own cursor.
fn entered(state: &mut State, sender: Fingerprint, effects: &mut Vec<Effect>) {
    if !is_on_desk(state, sender) {
        tracing::debug!(?sender, "a computer off the desk asked for control");
        return;
    }
    match state.control {
        Control::Here => {}
        // Both crossed at once: the one that is entered gives way.
        Control::Sending { to } => {
            effects.push(Effect::ReleaseCapture);
            tell(state, to, Message::Leave, effects);
        }
        Control::Receiving { from } if from == sender => return,
        Control::Receiving { .. } => effects.push(Effect::ReleaseEmulated),
    }
    set_control(state, Control::Receiving { from: sender });
}

/// Where the pointer goes on from, once it reached an edge of the computer it was sent to.
enum Beyond {
    ThisComputer,
    Computer(Fingerprint),
}

/// The computer in control decides where the pointer goes next: back here, on to a third computer, or nowhere.
fn reached_edge(state: &mut State, sender: Fingerprint, edge: Edge, effects: &mut Vec<Effect>) {
    let Control::Sending { to } = state.control else {
        return;
    };
    if to != sender {
        return;
    }
    match beyond(state, to, edge) {
        Some(Beyond::ThisComputer) => {
            effects.push(Effect::ReleaseCapture);
            tell(state, to, Message::Leave, effects);
            set_control(state, Control::Here);
        }
        Some(Beyond::Computer(next)) => {
            tell(state, to, Message::Leave, effects);
            tell(
                state,
                next,
                Message::Enter {
                    edge: edge.opposite(),
                },
                effects,
            );
            set_control(state, Control::Sending { to: next });
        }
        None => {}
    }
}

fn beyond(state: &State, of: Fingerprint, edge: Edge) -> Option<Beyond> {
    let at = state
        .desk
        .placed()
        .iter()
        .find(|placed| placed.computer.id.is_fingerprint(of))?;
    let neighbour = state.desk.neighbour(&at.computer.id, edge)?;
    if neighbour.computer.id == state.this_computer.id {
        return Some(Beyond::ThisComputer);
    }
    state
        .connections
        .fingerprint_of(&neighbour.computer.id)
        .map(Beyond::Computer)
}

/// The computer in control, or the one the pointer is on, is gone: its connection closed or it left the desk. What was
/// captured or put in for it is let go.
pub(crate) fn control_lost(state: &mut State, gone: Fingerprint, effects: &mut Vec<Effect>) {
    match state.control {
        Control::Sending { to } if to == gone => {
            effects.push(Effect::ReleaseCapture);
            // Said only while its connection still stands, as when it was taken off the desk.
            tell(state, to, Message::Leave, effects);
            set_control(state, Control::Here);
        }
        Control::Receiving { from } if from == gone => {
            effects.push(Effect::ReleaseEmulated);
            set_control(state, Control::Here);
        }
        Control::Here | Control::Sending { .. } | Control::Receiving { .. } => {}
    }
}

/// Which edges to watch: those with a connected computer of the desk beside them, while sharing. Told only when they
/// change. Receiving watches too: the edge the put-in cursor reaches has to be known.
pub(crate) fn watch_edges(state: &mut State, effects: &mut Vec<Effect>) {
    let sharing = matches!(state.phase, Phase::Sharing { .. });
    let wanted = Edge::ALL
        .map(|edge| sharing && connected_neighbour(state, &state.this_computer.id, edge).is_some());
    if wanted == state.watched {
        return;
    }
    state.watched = wanted;
    if sharing {
        let edges = Edge::ALL
            .into_iter()
            .zip(wanted)
            .filter_map(|(edge, watched)| watched.then_some(edge))
            .collect();
        effects.push(Effect::WatchEdges(edges));
    }
}

/// The computer on the desk beside `of` on `edge`, when a connection stands to it.
fn connected_neighbour(state: &State, of: &ComputerId, edge: Edge) -> Option<Fingerprint> {
    let neighbour = state.desk.neighbour(of, edge)?;
    state.connections.fingerprint_of(&neighbour.computer.id)
}

fn is_on_desk(state: &State, fingerprint: Fingerprint) -> bool {
    state
        .desk
        .placed()
        .iter()
        .any(|placed| placed.computer.id.is_fingerprint(fingerprint))
}

/// Says `message` to `to` when a connection stands to it.
fn tell(state: &State, to: Fingerprint, message: Message, effects: &mut Vec<Effect>) {
    if let Some(connection) = state.connections.connection_to(to) {
        effects.push(Effect::Send {
            connection,
            message,
        });
    }
}

fn set_control(state: &mut State, control: Control) {
    tracing::debug!(?control, "control changed");
    state.control = control;
}
