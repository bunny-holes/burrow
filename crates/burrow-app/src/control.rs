//! Who is in control of the mouse and keyboard: where the pointer goes when it crosses an edge, whose input is put in,
//! and which edges are worth watching. A decision about input is made here and nowhere else.
//!
//! These run for every pointer event, so none of them allocates: computers are told apart by fingerprint, and an id is
//! compared with one in place (`ComputerId::is_fingerprint`).

use burrow_domain::{ComputerId, Edge, Fingerprint, Input};

use crate::effect::Effect;
use crate::logged::{Beyond, Short, name_of, side};
use crate::port::transport::{ConnectionId, Message};
use crate::state::{Control, Phase, State};

/// The pointer crossed `edge` of this computer's screen and is captured.
pub(crate) fn crossed(state: &mut State, edge: Edge, effects: &mut Vec<Effect>) {
    match state.control {
        Control::Here => cross_toward_neighbour(state, edge, effects),
        Control::Receiving { from } => {
            tracing::info!(
                fingerprint = %Short(from),
                "the put-in pointer reached this computer's {} edge: telling {}, which is in control",
                side(edge),
                name_of(state, from)
            );
            effects.push(Effect::ReleaseCapture);
            tell(state, from, Message::ReachedEdge { edge }, effects);
        }
        Control::Sending { .. } => {
            tracing::debug!("crossed again while sending: ignored");
        }
    }
}

/// An edge is captured only when the computer beyond it is watched for, so a capture that comes anyway is given back.
fn cross_toward_neighbour(state: &mut State, edge: Edge, effects: &mut Vec<Effect>) {
    let Some(to) = connected_neighbour(state, &state.this_computer.id, edge) else {
        tracing::info!(
            "the pointer crossed the {} edge, but no connected computer is beyond it: given back",
            side(edge)
        );
        effects.push(Effect::ReleaseCapture);
        return;
    };
    tracing::info!(
        fingerprint = %Short(to),
        "the pointer crossed the {} edge: sending the mouse and keyboard to {}",
        side(edge),
        name_of(state, to)
    );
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
pub(crate) fn captured(state: &mut State, input: Input, effects: &mut Vec<Effect>) {
    let Control::Sending { to } = state.control else {
        tracing::debug!("captured input while not sending: dropped");
        return;
    };
    state.inputs += 1;
    if state.inputs == 1 {
        tracing::info!(
            fingerprint = %Short(to),
            "the first input went to {}",
            name_of(state, to)
        );
    }
    tell(state, to, Message::Input(input), effects);
}

/// The user took the pointer and keyboard back with the release keys: capture has ended already.
pub(crate) fn capture_released(state: &mut State, effects: &mut Vec<Effect>) {
    let Control::Sending { to } = state.control else {
        tracing::debug!("the capture was released while not sending");
        return;
    };
    tracing::info!(
        fingerprint = %Short(to),
        "the release keys brought the mouse and keyboard back from {} after {} inputs",
        name_of(state, to),
        state.inputs
    );
    tell(state, to, Message::Leave, effects);
    set_control(state, Control::Here);
}

/// What a computer said on a connection. It is believed only as far as the desk trusts it.
pub(crate) fn received(
    state: &mut State,
    connection: ConnectionId,
    message: Message,
    effects: &mut Vec<Effect>,
) {
    let Some(sender) = state.connections.fingerprint_on(connection) else {
        tracing::debug!(
            ?connection,
            "a message on a connection that does not stand: left out"
        );
        return;
    };
    match message {
        Message::Enter { .. } => entered(state, sender, effects),
        Message::Input(input) => put_in(state, sender, input, effects),
        Message::Leave => left(state, sender, effects),
        Message::ReachedEdge { edge } => reached_edge(state, sender, edge, effects),
    }
}

/// What the computer in control does is put in; from any other computer it is left out. Only the count and the first one
/// are logged, never what it was.
fn put_in(state: &mut State, sender: Fingerprint, input: Input, effects: &mut Vec<Effect>) {
    if state.control != (Control::Receiving { from: sender }) {
        tracing::debug!(
            name = %name_of(state, sender),
            "input from a computer not in control: left out"
        );
        return;
    }
    state.inputs += 1;
    if state.inputs == 1 {
        tracing::info!(
            fingerprint = %Short(sender),
            "the first input from {} was put in",
            name_of(state, sender)
        );
    }
    effects.push(Effect::Emulate(input));
}

fn left(state: &mut State, sender: Fingerprint, effects: &mut Vec<Effect>) {
    if state.control != (Control::Receiving { from: sender }) {
        tracing::debug!(
            name = %name_of(state, sender),
            "a computer not in control gave control back: ignored"
        );
        return;
    }
    tracing::info!(
        fingerprint = %Short(sender),
        "{} gave control back after {} inputs put in",
        name_of(state, sender),
        state.inputs
    );
    effects.push(Effect::ReleaseEmulated);
    set_control(state, Control::Here);
}

/// Only a computer the user placed on the desk may take control: a connection alone is not trusted (`PLAN.md` §0). Where
/// along the edge it came in does not matter: the pointer goes on from this computer's own cursor.
fn entered(state: &mut State, sender: Fingerprint, effects: &mut Vec<Effect>) {
    if !is_on_desk(state, sender) {
        tracing::warn!(
            name = %name_of(state, sender),
            fingerprint = %Short(sender),
            "a computer not on the desk asked for control: refused"
        );
        return;
    }
    match state.control {
        Control::Here => {}
        // Both crossed at once: the one that is entered gives way.
        Control::Sending { to } => {
            tracing::info!(
                fingerprint = %Short(sender),
                "both crossed at once: giving way to {}",
                name_of(state, sender)
            );
            effects.push(Effect::ReleaseCapture);
            tell(state, to, Message::Leave, effects);
        }
        Control::Receiving { from } if from == sender => return,
        Control::Receiving { .. } => effects.push(Effect::ReleaseEmulated),
    }
    tracing::info!(
        fingerprint = %Short(sender),
        "{} took control: its input is put in here",
        name_of(state, sender)
    );
    set_control(state, Control::Receiving { from: sender });
}

/// Where the pointer goes on from, once it reached an edge of the computer it was sent to.
enum Past {
    ThisComputer,
    Computer(Fingerprint),
}

/// The computer in control decides where the pointer goes next: back here, on to a third computer, or nowhere.
fn reached_edge(state: &mut State, sender: Fingerprint, edge: Edge, effects: &mut Vec<Effect>) {
    let Control::Sending { to } = state.control else {
        tracing::debug!(
            edge = side(edge),
            "a computer says the pointer reached its edge while this one is not sending: ignored"
        );
        return;
    };
    if to != sender {
        tracing::debug!(
            edge = side(edge),
            "a computer the pointer is not on says it reached its edge: ignored"
        );
        return;
    }
    match beyond(state, to, edge) {
        Some(Past::ThisComputer) => {
            tracing::info!(
                fingerprint = %Short(to),
                "{} says the pointer reached its {} edge: coming back here",
                name_of(state, to),
                side(edge)
            );
            effects.push(Effect::ReleaseCapture);
            tell(state, to, Message::Leave, effects);
            set_control(state, Control::Here);
        }
        Some(Past::Computer(next)) => {
            tracing::info!(
                fingerprint = %Short(to),
                "{} says the pointer reached its {} edge: handing on to {}",
                name_of(state, to),
                side(edge),
                name_of(state, next)
            );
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
        None => {
            tracing::info!(
                fingerprint = %Short(to),
                "{} says the pointer reached its {} edge: nobody connected is beyond it: staying",
                name_of(state, to),
                side(edge)
            );
        }
    }
}

fn beyond(state: &State, of: Fingerprint, edge: Edge) -> Option<Past> {
    let at = state
        .desk
        .placed()
        .iter()
        .find(|placed| placed.computer.id.is_fingerprint(of))?;
    let neighbour = state.desk.neighbour(&at.computer.id, edge)?;
    if neighbour.computer.id == state.this_computer.id {
        return Some(Past::ThisComputer);
    }
    state
        .connections
        .fingerprint_of(&neighbour.computer.id)
        .map(Past::Computer)
}

/// The computer in control, or the one the pointer is on, is gone: its connection closed or it left the desk. What was
/// captured or put in for it is let go.
pub(crate) fn control_lost(state: &mut State, gone: Fingerprint, effects: &mut Vec<Effect>) {
    match state.control {
        Control::Sending { to } if to == gone => {
            tracing::info!(
                fingerprint = %Short(to),
                "{} is gone while sending to it: the mouse and keyboard came back after {} inputs",
                name_of(state, to),
                state.inputs
            );
            effects.push(Effect::ReleaseCapture);
            // Said only while its connection still stands, as when it was taken off the desk.
            tell(state, to, Message::Leave, effects);
            set_control(state, Control::Here);
        }
        Control::Receiving { from } if from == gone => {
            tracing::info!(
                fingerprint = %Short(from),
                "{}, which was in control, is gone: every key and button here was let go",
                name_of(state, from)
            );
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
            .collect::<Vec<_>>();
        if edges.is_empty() {
            tracing::info!("watching no edge: no connected computer beside this one on the desk");
        } else {
            tracing::info!(
                ?edges,
                toward = %Beyond { state, edges: &edges },
                "watching edges"
            );
        }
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
    state.control = control;
    state.inputs = 0;
}
