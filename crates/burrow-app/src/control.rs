//! Who is in control of the mouse and keyboard: where the pointer goes when it crosses an edge, whose input is put in,
//! which edges are worth watching, and when what is held down is let go. A decision about input is made here and
//! nowhere else.
//!
//! These run for every pointer event, so none of them allocates: computers are told apart by fingerprint, and an id is
//! compared with one in place (`ComputerId::is_fingerprint`).

use std::time::Duration;

use burrow_domain::{Along, ComputerId, Edge, Fingerprint, Input, Timestamp};

use crate::effect::Effect;
use crate::logged::{Beyond, Short, name_of, side};
use crate::port::input_capture::Screen;
use crate::port::transport::{ConnectionId, Message};
use crate::snapshot::InControl;
use crate::state::{Control, Phase, State};

/// How long to wait for the computer in control before releasing keys and buttons and cancelling its gesture.
/// Longer than a hiccup of a LAN, short enough that a stuck key types little.
const QUIET: Duration = Duration::from_millis(400);

/// More inputs than this from the computer in control within one second is no person: a mouse that reports a thousand
/// times a second, typing and scrolling at once stay well below it.
const FLOOD: u32 = 4000;

const FLOOD_WINDOW: Duration = Duration::from_secs(1);

/// The inputs put in during the current second, counted to tell a person from a flood.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Flood {
    since: Timestamp,
    count: u32,
}

impl Flood {
    /// Counts one more input at `now` and says whether the second it falls in has had too many.
    fn overflows(&mut self, now: Timestamp) -> bool {
        if now.since(self.since) >= FLOOD_WINDOW {
            *self = Self {
                since: now,
                count: 0,
            };
        }
        self.count += 1;
        self.count > FLOOD
    }
}

/// This computer's own pointer crossed `edge` of its screen, there `along` it, and is captured. The edge it just came in
/// over is crossed again at once too: a hand that keeps moving is not stopped there.
pub(crate) fn crossed(
    state: &mut State,
    now: Timestamp,
    edge: Edge,
    along: Along,
    effects: &mut Vec<Effect>,
) {
    match state.control {
        Control::Here => cross_toward_neighbour(state, now, edge, along, effects),
        // Using this computer's own mouse takes control back first (`own_input`), so this is a hand here racing it.
        Control::Receiving { .. } => {
            tracing::debug!(
                edge = side(edge),
                "this computer's own pointer crossed while another computer is in control: given back"
            );
            effects.push(Effect::ReleaseCapture);
        }
        Control::Sending { .. } => {
            tracing::debug!("crossed again while sending: ignored");
        }
    }
}

/// The pointer put in from the computer in control reached `edge` of this computer's screen, there `along` it: that
/// computer decides where it goes next. Nothing is captured, so nothing is given back.
pub(crate) fn reached(state: &mut State, edge: Edge, along: Along, effects: &mut Vec<Effect>) {
    let Control::Receiving { from } = state.control else {
        tracing::debug!(
            edge = side(edge),
            "the put-in pointer reached an edge while nobody else is in control: ignored"
        );
        return;
    };
    tracing::info!(
        fingerprint = %Short(from),
        "the put-in pointer reached this computer's {} edge: telling {}, which is in control",
        side(edge),
        name_of(state, from)
    );
    tell(state, from, Message::ReachedEdge { edge, along }, effects);
}

/// An edge is captured only when the computer beyond it is watched for, so a capture that comes anyway is given back.
/// The pointer comes in over that computer's facing edge at the same place along it.
fn cross_toward_neighbour(
    state: &mut State,
    now: Timestamp,
    edge: Edge,
    along: Along,
    effects: &mut Vec<Effect>,
) {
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
            along,
        },
        effects,
    );
    set_control(state, now, Control::Sending { to });
}

/// What the user did while the pointer and keyboard are captured. Only a computer the pointer was sent to hears it.
pub(crate) fn captured(state: &mut State, now: Timestamp, input: Input, effects: &mut Vec<Effect>) {
    let Control::Sending { to } = state.control else {
        tracing::debug!("captured input while not sending: dropped");
        return;
    };
    // A crossing to a third computer can leave the rest of a gesture without its beginning. Only the gesture is noted
    // here: the computer the pointer is on keeps what is held down there, and probes keep it alive.
    match input {
        Input::Gesture(_) if !state.held.note(input) => return,
        // Secure fields can hide keyboard events from the receiving session's observer.
        // Starting a deadline here could redirect the rest of a password to this computer.
        Input::Key { .. } | Input::KeyRepeat { .. } | Input::Gesture(_) => {}
        Input::Motion { .. }
        | Input::Button { .. }
        | Input::Wheel { .. }
        | Input::Scroll { .. } => {
            state.return_home.sent_input(now);
        }
    }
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

/// The capture ended while sending: the user took the pointer and keyboard back with the release keys, or the OS took
/// them away. A capture the core released itself ends after control has left `Sending`, and changes nothing.
pub(crate) fn capture_released(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    let Control::Sending { to } = state.control else {
        tracing::debug!("the capture ended while not sending");
        return;
    };
    tracing::info!(
        fingerprint = %Short(to),
        "the capture ended, by the release keys or the OS: the mouse and keyboard came back from {} after {} inputs",
        name_of(state, to),
        state.inputs
    );
    tell(state, to, Message::Leave, effects);
    set_control(state, now, Control::Here);
}

/// This computer's own mouse or keyboard was used: a person here takes it back from the computer in control, and what
/// that computer held down here is let go (`PLAN.md` §0).
pub(crate) fn own_input(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    let Control::Receiving { from } = state.control else {
        tracing::debug!(
            "this computer's own input while nobody else is in control: nothing to take back"
        );
        return;
    };
    tracing::info!(
        fingerprint = %Short(from),
        "this computer's own mouse or keyboard was used: taking control back from {} after {} inputs put in",
        name_of(state, from),
        state.inputs
    );
    effects.push(Effect::ReleaseEmulated);
    tell(state, from, Message::Leave, effects);
    set_control(state, now, Control::Here);
}

/// Check before processing even a queued reply or pointer event. A busy mailbox need never time out.
pub(crate) fn check_quiet(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    let quiet = now.since(state.last_input);
    match state.control {
        Control::Sending { .. } if state.return_home.expired(now) => {
            if state.return_home.silent(now) {
                tracing::warn!("the other computer stopped answering: coming home");
            } else {
                tracing::warn!(
                    "the other computer answers but reports no input progress: coming home"
                );
            }
            let_go(state, now, effects);
        }
        Control::Receiving { from } if !state.held.is_empty() && quiet >= QUIET => {
            tracing::info!(
                fingerprint = %Short(from),
                milliseconds = quiet.as_millis(),
                "{} went quiet while holding input here: released all input",
                name_of(state, from)
            );
            effects.push(Effect::ReleaseEmulated);
            state.held.clear();
        }
        Control::Here | Control::Sending { .. } | Control::Receiving { .. } => {}
    }
}

/// While sending, asks the other computer how it does, and tells the capture the core still runs: a capture the core
/// stops keeping is let go without it (`KEEP_FOR`).
pub(crate) fn probe(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    if let Control::Sending { to } = state.control
        && let Some(number) = state.return_home.probe(now)
    {
        tell(state, to, Message::Probe(number), effects);
        effects.push(Effect::KeepCapture);
    }
}

/// The user asked for the mouse and keyboard back. On the computer they were sent from, the capture ends and the other
/// computer hears `Leave`; on the computer they were sent to, what is held down here is let go and the computer in
/// control hears `Leave`, which ends its capture there. Should that computer not hear it, it stops getting answers to
/// its probes and comes home by itself (`ReturnHome`).
pub(crate) fn bring_back(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    match state.control {
        Control::Here => {
            tracing::debug!("the pointer was asked back while it is here: nothing to do");
        }
        Control::Sending { to } => {
            tracing::info!(
                fingerprint = %Short(to),
                "the user asked for the pointer back from {}",
                name_of(state, to)
            );
            let_go(state, now, effects);
        }
        Control::Receiving { from } => {
            tracing::info!(
                fingerprint = %Short(from),
                "the user asked for the pointer back from here: telling {}, which is in control",
                name_of(state, from)
            );
            let_go(state, now, effects);
        }
    }
}

/// Which way the mouse and keyboard went, for the screen.
pub(crate) fn in_control(state: &State) -> InControl {
    match state.control {
        Control::Here => InControl::Here,
        Control::Sending { to } => InControl::Sending {
            to: name_of(state, to).to_owned(),
        },
        Control::Receiving { from } => InControl::Receiving {
            from: name_of(state, from).to_owned(),
        },
    }
}

pub(crate) fn wake_at(state: &State) -> Option<Timestamp> {
    match state.control {
        Control::Sending { .. } => Some(state.return_home.wake_at()),
        Control::Receiving { .. } if !state.held.is_empty() => Some(state.last_input + QUIET),
        Control::Here | Control::Receiving { .. } => None,
    }
}

/// What a computer said on a connection. It is believed only as far as the desk trusts it.
pub(crate) fn received(
    state: &mut State,
    now: Timestamp,
    connection: ConnectionId,
    message: &Message,
    effects: &mut Vec<Effect>,
) {
    let Some(sender) = state.connections.fingerprint_on(connection) else {
        tracing::debug!(
            ?connection,
            "a message on a connection that does not stand: left out"
        );
        return;
    };
    match *message {
        Message::Enter { edge, along } => entered(state, now, sender, edge, along, effects),
        Message::Input(input) => put_in(state, now, sender, input, effects),
        Message::Leave => left(state, now, sender, effects),
        Message::ReachedEdge { edge, along } => {
            reached_edge(state, now, sender, edge, along, effects);
        }
        Message::Probe(probe) => {
            if state.control == (Control::Receiving { from: sender }) {
                state.last_input = now;
                effects.push(Effect::ReadProgress { connection, probe });
            }
        }
        Message::Progress { probe, put_in } => {
            if state.control == (Control::Sending { to: sender }) {
                state.return_home.answered(now, probe, put_in);
            }
        }
        // `update` hands these to `pairing`, `remote_desktop` and `tailscale`.
        Message::Access(_)
        | Message::RemoteDesktop(_)
        | Message::TurnOnRemoteDesktop
        | Message::TriedRemoteDesktop(_)
        | Message::OpenRemoteDesktop
        | Message::RemoteDesktopShows(_)
        | Message::Pair { .. }
        | Message::Accepted
        | Message::Taken { .. }
        | Message::Decline
        | Message::Unpair
        | Message::Trusts
        | Message::AnswersAt(_) => {}
    }
}

/// What the computer in control does is put in; from any other computer it is left out. Only the count and the first one
/// are logged, never what it was. A flood is no person: everything is let go and control comes back here.
fn put_in(
    state: &mut State,
    now: Timestamp,
    sender: Fingerprint,
    input: Input,
    effects: &mut Vec<Effect>,
) {
    if state.control != (Control::Receiving { from: sender }) {
        tracing::debug!(
            name = %name_of(state, sender),
            "input from a computer not in control: left out"
        );
        return;
    }
    if state.flood.overflows(now) {
        tracing::warn!(
            fingerprint = %Short(sender),
            limit = FLOOD,
            "{} sent more input in a second than a person makes: all input here was released and control came back",
            name_of(state, sender)
        );
        effects.push(Effect::ReleaseEmulated);
        tell(state, sender, Message::Leave, effects);
        set_control(state, now, Control::Here);
        return;
    }
    if !state.held.note(input) {
        return;
    }
    state.inputs += 1;
    if state.inputs == 1 {
        tracing::info!(
            fingerprint = %Short(sender),
            "the first input from {} went to the emulator",
            name_of(state, sender)
        );
    }
    state.last_input = now;
    effects.push(Effect::Emulate(input));
}

/// From the computer in control: it gives control back. From the computer the pointer is on: someone there took it.
fn left(state: &mut State, now: Timestamp, sender: Fingerprint, effects: &mut Vec<Effect>) {
    match state.control {
        Control::Receiving { from } if from == sender => {
            tracing::info!(
                fingerprint = %Short(sender),
                "{} gave control back after {} inputs put in",
                name_of(state, sender),
                state.inputs
            );
            effects.push(Effect::ReleaseEmulated);
        }
        Control::Sending { to } if to == sender => {
            tracing::info!(
                fingerprint = %Short(sender),
                "{} was used where it stands and took control back: the mouse and keyboard came back after {} inputs",
                name_of(state, sender),
                state.inputs
            );
            effects.push(Effect::ReleaseCapture);
            // Perhaps it said so before it heard of this crossing, about the one before. Then it takes itself for driven
            // from here now.
            if !state.return_home.was_answered() {
                tell(state, sender, Message::Leave, effects);
            }
        }
        Control::Here | Control::Sending { .. } | Control::Receiving { .. } => {
            tracing::debug!(
                name = %name_of(state, sender),
                "a computer control is not with said leave: ignored"
            );
            return;
        }
    }
    set_control(state, now, Control::Here);
}

/// Only a computer the user placed on the desk may take control: a connection alone is not trusted (`PLAN.md` §0). The
/// cursor comes in over `edge` at the same place `along` it as it left the sender's screen.
fn entered(
    state: &mut State,
    now: Timestamp,
    sender: Fingerprint,
    edge: Edge,
    along: Along,
    effects: &mut Vec<Effect>,
) {
    if !state.input_access().controllable()
        || state
            .computer_on_desk(sender)
            .is_none_or(|computer| state.connections.controllable(&computer.id).is_none())
    {
        tell(state, sender, Message::Leave, effects);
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
            // Given back where the pointer comes in, so it does not land where it crossed after the entry.
            effects.push(Effect::ReleaseCaptureTo { edge, along });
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
    set_control(state, now, Control::Receiving { from: sender });
    state.arrived = Some(edge);
    effects.push(Effect::Enter { edge, along });
}

/// Where the pointer goes on from, once it reached an edge of the computer it was sent to.
enum Past {
    ThisComputer,
    Computer(Fingerprint),
}

/// The computer in control decides where the pointer goes next: back here, on to a third computer, or nowhere. Wherever
/// it goes, it comes in over the facing edge at the same place `along` it.
fn reached_edge(
    state: &mut State,
    now: Timestamp,
    sender: Fingerprint,
    edge: Edge,
    along: Along,
    effects: &mut Vec<Effect>,
) {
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
            effects.push(Effect::ReleaseCaptureTo {
                edge: edge.opposite(),
                along,
            });
            tell(state, to, Message::Leave, effects);
            set_control(state, now, Control::Here);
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
                    along,
                },
                effects,
            );
            set_control(state, now, Control::Sending { to: next });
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
    let desk = state.places.desk();
    let at = desk
        .placed()
        .iter()
        .find(|placed| placed.computer.id.is_fingerprint(of))?;
    let neighbour = desk.neighbour(&at.computer.id, edge)?;
    if neighbour.computer.id == state.this_computer.id {
        return Some(Past::ThisComputer);
    }
    state
        .connections
        .controllable(&neighbour.computer.id)
        .map(Past::Computer)
}

/// The connection carrying control closed, was replaced, or its computer left the desk. What was captured or put in
/// for it is let go.
pub(crate) fn control_lost(
    state: &mut State,
    now: Timestamp,
    gone: Fingerprint,
    effects: &mut Vec<Effect>,
) {
    match state.control {
        Control::Sending { to } if to == gone => {
            tracing::info!(
                fingerprint = %Short(to),
                "{} is gone while sending to it: the mouse and keyboard came back after {} inputs",
                name_of(state, to),
                state.inputs
            );
            effects.push(Effect::ReleaseCapture);
            // Only taking it off the desk can leave the old stream open. A Leave on a replacement stream
            // could end a new crossing in the other direction.
            if state.computer_on_desk(to).is_none() {
                tell(state, to, Message::Leave, effects);
            }
            set_control(state, now, Control::Here);
        }
        Control::Receiving { from } if from == gone => {
            tracing::info!(
                fingerprint = %Short(from),
                "{}, which was in control, is gone: all input here was released",
                name_of(state, from)
            );
            effects.push(Effect::ReleaseEmulated);
            set_control(state, now, Control::Here);
        }
        Control::Here | Control::Sending { .. } | Control::Receiving { .. } => {}
    }
}

/// Control ends before the ports stop, so the other computer hears
/// `Leave` while its connection still stands and nothing stays held down here.
pub(crate) fn let_go(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
    match state.control {
        Control::Here => return,
        Control::Sending { to } => {
            effects.push(Effect::ReleaseCapture);
            tell(state, to, Message::Leave, effects);
        }
        Control::Receiving { from } => {
            effects.push(Effect::ReleaseEmulated);
            tell(state, from, Message::Leave, effects);
        }
    }
    tracing::info!("control ended: the mouse and keyboard are this computer's again");
    set_control(state, now, Control::Here);
}

/// Which edges to watch: those with a connected computer of the desk beside them, while sharing. Told only when they
/// change. Receiving watches too: the edge the put-in cursor reaches has to be known.
pub(crate) fn watch_edges(state: &mut State, effects: &mut Vec<Effect>) {
    let sharing = matches!(state.phase, Phase::Sharing { .. });
    // A third computer can be reached through a pair that is not adjacent on this desk.
    // While receiving, report the return edge to the controller even in that case. An
    // actual crossing still has to pass the local neighbour check.
    let return_edge = state
        .arrived
        .filter(|_| matches!(state.control, Control::Receiving { .. }));
    let wanted = Edge::ALL.map(|edge| {
        sharing
            && (return_edge == Some(edge)
                || connected_neighbour(state, &state.this_computer.id, edge).is_some())
    });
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
            tracing::info!("watching no edge for a crossing");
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

/// This computer's own mouse and keyboard are watched while another computer's input is put in here, and only then:
/// using them takes control back. Told only when it changes.
pub(crate) fn watch_own_input(state: &mut State, effects: &mut Vec<Effect>) {
    let wanted = matches!(state.control, Control::Receiving { .. });
    if wanted != state.watching_own_input {
        state.watching_own_input = wanted;
        effects.push(Effect::WatchOwnInput(wanted));
    }
}

/// The computer on the desk beside `of` on `edge`, when a connection stands to it and it placed this computer too: the
/// pointer goes only to a computer that takes it.
fn connected_neighbour(state: &State, of: &ComputerId, edge: Edge) -> Option<Fingerprint> {
    if state.screen != Screen::Ready || !state.input.controllable() {
        return None;
    }
    let neighbour = state.places.desk().neighbour(of, edge)?;
    state.connections.controllable(&neighbour.computer.id)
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

/// Control changes: nothing is held in the new one yet, and nothing has been said in it.
pub(crate) fn set_control(state: &mut State, now: Timestamp, control: Control) {
    if matches!(control, Control::Sending { .. }) {
        state.return_home.crossed(now);
    }
    state.control = control;
    state.inputs = 0;
    state.held.clear();
    state.last_input = now;
    state.flood = Flood::default();
    state.arrived = None;
}
