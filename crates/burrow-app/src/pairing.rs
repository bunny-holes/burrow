//! Pairing (`PLAN.md` §1): placing a computer on this desk asks it to place this one too. Its user types the code this
//! computer shows, and then each trusts the other. The computer whose user placed the other arranges the two: the other
//! shows it in the mirrored cell and cannot move it, only end the pairing. Every decision about pairing is made here.
//!
//! What they say: `Pair` (I placed you, in this cell; I arrange us), `Accepted` (I have you too), `Decline` (I will
//! not) and `Unpair` (I took you off). Two computers are paired while each has the other on its desk and has heard so
//! from it on the connection that stands.

use burrow_domain::{
    Arranger, Cell, Computer, ComputerId, ComputerName, Delivery, Fingerprint, Notice, NoticeKind,
    Os, PAIRING_PATIENCE, PAIRING_TRIES, PairingCode, Standing, Timestamp,
};

use crate::control;
use crate::effect::Effect;
use crate::logged::{Short, name_of};
use crate::port::transport::{ConnectionId, Message};
use crate::snapshot::{Toast, WindowToast};
use crate::state::State;
use crate::update::{Changed, announce_on_desk, keep_desk};

/// A computer that placed this one asks this one's user to place it too.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Ask {
    pub(crate) fingerprint: Fingerprint,
    /// Its id is the proved fingerprint; its name and OS are what it said of itself.
    pub(crate) computer: Computer,
    /// Where it has this computer on its desk: it goes in the mirrored cell here.
    pub(crate) cell: Cell,
    pub(crate) since: Timestamp,
    /// How many wrong codes the user typed so far, fewer than `PAIRING_TRIES`.
    pub(crate) wrong: u8,
}

/// What the computer at the other end of a connection said about pairing.
pub(crate) enum Said {
    Pair {
        name: ComputerName,
        os: Os,
        cell: Cell,
    },
    Accepted,
    Decline,
    Unpair,
}

/// Whether the computer with this fingerprint is on this desk and paired: then input, the clipboard and the pointer
/// cross between the two.
pub(crate) fn is_paired(state: &State, fingerprint: Fingerprint) -> bool {
    state.computer_on_desk(fingerprint).is_some() && state.connections.is_paired(fingerprint)
}

/// A connection stood to a computer: what this desk holds of it is said again, as nothing said on an earlier
/// connection carries over.
pub(crate) fn greet(state: &State, fingerprint: Fingerprint, effects: &mut Vec<Effect>) {
    let id = ComputerId::from_fingerprint(fingerprint);
    match state.desk.arranger_of(&id) {
        Some(Arranger::ThisComputer) => tell_where(state, fingerprint, effects),
        Some(Arranger::Other) => say(state, fingerprint, Message::Accepted, effects),
        None => {}
    }
}

/// The user placed a computer from the shelf: a question it asked is answered, and it is told where it stands.
pub(crate) fn placed(state: &mut State, id: &ComputerId, effects: &mut Vec<Effect>) {
    state.asks.retain(|ask| &ask.computer.id != id);
    if let Some(fingerprint) = state.connections.fingerprint_of(id) {
        tell_where(state, fingerprint, effects);
    }
}

/// Whether the user may move a computer on this desk: not one that arranges the two itself.
pub(crate) fn may_move(state: &State, id: &ComputerId) -> bool {
    if state.desk.arranger_of(id) == Some(Arranger::Other) {
        tracing::info!(
            name = %state.desk.find(id).map_or("?", |placed| placed.computer.name.as_str()),
            "not moved: that computer arranges the two, so only it moves them"
        );
        return false;
    }
    true
}

/// The user moved a computer this one arranges: it is told its new cell, and mirrors it.
pub(crate) fn moved(state: &State, id: &ComputerId, effects: &mut Vec<Effect>) {
    if let Some(fingerprint) = state.connections.fingerprint_of(id) {
        tell_where(state, fingerprint, effects);
    }
}

/// The user took a computer off this desk, or ended the pairing with it: it is told, and takes this one off too.
pub(crate) fn taken_off(state: &mut State, id: &ComputerId, effects: &mut Vec<Effect>) {
    let Some(fingerprint) = state.connections.fingerprint_of(id) else {
        return;
    };
    state.connections.unpair(fingerprint);
    say(state, fingerprint, Message::Unpair, effects);
}

/// What the computer at the other end of `connection` said about pairing.
pub(crate) fn received(
    state: &mut State,
    now: Timestamp,
    connection: ConnectionId,
    said: Said,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(fingerprint) = state.connections.fingerprint_on(connection) else {
        return Changed::No;
    };
    match said {
        Said::Pair { name, os, cell } => received_pair(
            state,
            now,
            fingerprint,
            Computer {
                id: ComputerId::from_fingerprint(fingerprint),
                name,
                os,
            },
            cell,
            effects,
        ),
        Said::Accepted => received_accepted(state, now, fingerprint, effects),
        Said::Decline => received_decline(state, now, fingerprint, effects),
        Said::Unpair => received_unpair(state, now, fingerprint, effects),
    }
}

/// It placed this computer and arranges the two. On this desk already, it is shown where it asks; otherwise the user is
/// asked, unless they set it aside.
fn received_pair(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    sender: Computer,
    cell: Cell,
    effects: &mut Vec<Effect>,
) -> Changed {
    match state.desk.arranger_of(&sender.id) {
        Some(Arranger::Other) => follow(state, now, fingerprint, sender, cell, effects),
        Some(Arranger::ThisComputer) if state.this_fingerprint < fingerprint => {
            // Both arrange, as two desks kept by an earlier build do: the smaller fingerprint does, and the other
            // follows when it hears this one's `Pair`, said when the connection stood.
            tracing::info!(name = %sender.name, fingerprint = %Short(fingerprint),
                "both computers arrange the two: this one keeps arranging, as its fingerprint is the smaller");
            Changed::No
        }
        Some(Arranger::ThisComputer) => {
            tracing::info!(name = %sender.name, fingerprint = %Short(fingerprint),
                "both computers arrange the two: it does, as its fingerprint is the smaller, so its desk is followed");
            follow(state, now, fingerprint, sender, cell, effects)
        }
        None => ask(state, now, fingerprint, sender, cell, effects),
    }
}

/// Shows the computer that arranges the two in the cell it asks for, mirrored, and says so.
fn follow(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    sender: Computer,
    cell: Cell,
    effects: &mut Vec<Effect>,
) -> Changed {
    let name = sender.name.clone();
    let before = state
        .desk
        .find(&sender.id)
        .map(|placed| (placed.cell, placed.arranger));
    let Some(stands) = state.desk.follow(sender, cell.mirrored()) else {
        tracing::info!(%name, "it arranges the two, but no cell of the desk is free: ended");
        return end(state, now, fingerprint, effects);
    };
    let changed = before != Some((stands, Arranger::Other));
    if changed {
        if let Some((was, _)) = before {
            tracing::info!(%name, column = stands.column(), row = stands.row(),
                was_column = was.column(), was_row = was.row(),
                "the two desks did not mirror each other: this one now mirrors the desk of the computer that arranges the two");
        } else {
            tracing::info!(%name, column = stands.column(), row = stands.row(),
                "shown where the computer that arranges the two has it, mirrored");
        }
        keep_desk(state, effects);
    }
    say(state, fingerprint, Message::Accepted, effects);
    if paired_now(state, now, fingerprint, effects) || changed {
        Changed::Yes
    } else {
        Changed::No
    }
}

/// It has this computer on its desk, arranged by this one.
fn received_accepted(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> Changed {
    let id = ComputerId::from_fingerprint(fingerprint);
    match state.desk.arranger_of(&id) {
        Some(Arranger::ThisComputer) => {
            if paired_now(state, now, fingerprint, effects) {
                Changed::Yes
            } else {
                Changed::No
            }
        }
        Some(Arranger::Other) if state.this_fingerprint < fingerprint => {
            // Each takes the other for the one that arranges: the smaller fingerprint does.
            tracing::info!(name = %name_of(state, fingerprint), "each computer takes the other to arrange: this one does, as its fingerprint is the smaller");
            state.desk.set_arranger(&id, Arranger::ThisComputer);
            keep_desk(state, effects);
            tell_where(state, fingerprint, effects);
            Changed::Yes
        }
        Some(Arranger::Other) => Changed::No,
        None => {
            tracing::info!(fingerprint = %Short(fingerprint), "it has this computer on its desk, but this one does not have it: told to take it off");
            say(state, fingerprint, Message::Unpair, effects);
            Changed::No
        }
    }
}

/// It will not place this computer, so it comes off this desk and the user is told.
fn received_decline(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(computer) = state.computer_on_desk(fingerprint).cloned() else {
        tracing::debug!(fingerprint = %Short(fingerprint), "declined by a computer not on the desk: nothing to undo");
        return Changed::No;
    };
    if state.desk.arranger_of(&computer.id) != Some(Arranger::ThisComputer)
        || state.connections.is_paired(fingerprint)
    {
        tracing::debug!(name = %computer.name, "declined by a computer that is not waiting: ignored");
        return Changed::No;
    }
    tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "it declined to place this computer: taken off the desk");
    take_off(state, now, &computer, effects);
    state.toasts_shown += 1;
    state.toast = Some(WindowToast {
        number: state.toasts_shown,
        toast: Toast::Declined(computer),
    });
    Changed::Yes
}

/// It took this computer off its desk, so it comes off this one too and the user is told.
fn received_unpair(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> Changed {
    let asked = state.asks.len();
    state.asks.retain(|ask| ask.fingerprint != fingerprint);
    let Some(computer) = state.computer_on_desk(fingerprint).cloned() else {
        return if state.asks.len() == asked {
            Changed::No
        } else {
            Changed::Yes
        };
    };
    tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "it ended the pairing: taken off the desk");
    announce_on_desk(state, now, NoticeKind::PairingEnded, fingerprint, effects);
    take_off(state, now, &computer, effects);
    Changed::Yes
}

/// The user typed a code for a computer that asks. The right one places that computer in the mirror of the cell it has
/// this one in; a wrong one counts, and the last allowed ends the ask.
pub(crate) fn code_entered(
    state: &mut State,
    computer: &ComputerId,
    code: PairingCode,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(at) = state
        .asks
        .iter()
        .position(|ask| &ask.computer.id == computer)
    else {
        return Changed::No;
    };
    let fingerprint = state.asks[at].fingerprint;
    let Some(proved) = state.connections.code_with(fingerprint) else {
        return Changed::No;
    };
    // Neither code goes into the log: the typed one is something the user typed.
    if code != proved {
        state.asks[at].wrong += 1;
        let ask = &state.asks[at];
        if ask.wrong >= PAIRING_TRIES {
            tracing::info!(name = %ask.computer.name, "{PAIRING_TRIES} wrong codes: declined");
            end_ask(state, at, effects);
        } else {
            tracing::info!(name = %ask.computer.name, tries_left = PAIRING_TRIES - ask.wrong, "a wrong code");
        }
        return Changed::Yes;
    }
    let ask = state.asks.remove(at);
    let name = ask.computer.name.clone();
    let Some(cell) = state.desk.follow(ask.computer, ask.cell.mirrored()) else {
        tracing::info!(%name, "the right code, but no cell of the desk is free: declined");
        say(state, fingerprint, Message::Decline, effects);
        return Changed::Yes;
    };
    tracing::info!(%name, column = cell.column(), row = cell.row(), "the right code: placed on the desk, arranged by it, paired");
    keep_desk(state, effects);
    // The user paired them just now, so that is no news to announce.
    state.connections.pair(fingerprint);
    say(state, fingerprint, Message::Accepted, effects);
    Changed::Yes
}

/// The user said no to a computer that asks.
pub(crate) fn declined_by_user(
    state: &mut State,
    computer: &ComputerId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(at) = state
        .asks
        .iter()
        .position(|ask| &ask.computer.id == computer)
    else {
        return Changed::No;
    };
    tracing::info!(name = %state.asks[at].computer.name, "the user declined to pair");
    end_ask(state, at, effects);
    Changed::Yes
}

/// An ask the user left for `PAIRING_PATIENCE` ends as declined. Checked at every message: a connection that stands
/// measures its round trip every second, so it is never much later.
pub(crate) fn expire(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    let mut changed = Changed::No;
    while let Some(at) = state
        .asks
        .iter()
        .position(|ask| now.since(ask.since) >= PAIRING_PATIENCE)
    {
        tracing::info!(name = %state.asks[at].computer.name, "nobody answered in time: declined");
        end_ask(state, at, effects);
        changed = Changed::Yes;
    }
    changed
}

/// The connection to a computer that asked closed, so there is nothing left to answer.
pub(crate) fn connection_lost(state: &mut State, fingerprint: Fingerprint) {
    state.asks.retain(|ask| ask.fingerprint != fingerprint);
}

fn ask(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    computer: Computer,
    cell: Cell,
    effects: &mut Vec<Effect>,
) -> Changed {
    let ignored = state
        .shelf
        .find(&computer.id, &state.desk)
        .is_some_and(|on_shelf| on_shelf.standing == Standing::Ignored);
    if ignored {
        tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "asked to pair, but the user ignored it: declined");
        say(state, fingerprint, Message::Decline, effects);
        return Changed::No;
    }
    if let Some(asking) = state
        .asks
        .iter_mut()
        .find(|ask| ask.fingerprint == fingerprint)
    {
        // It moved this computer while asking: the answer goes where it has it now.
        asking.cell = cell;
        return Changed::No;
    }
    tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "it placed this computer: asking the user for the code it shows");
    if state.window.delivery() == Delivery::Os {
        effects.push(Effect::Notify(Notice {
            kind: NoticeKind::PairingAsked,
            computer: computer.clone(),
        }));
    }
    state.asks.push(Ask {
        fingerprint,
        computer,
        cell,
        since: now,
        wrong: 0,
    });
    Changed::Yes
}

/// The two are paired on the connection that stands. The first time on it, a computer this one arranges is announced
/// as connected: its user typed the code, or it came back. Whether it was new.
fn paired_now(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> bool {
    if !state.connections.pair(fingerprint) {
        return false;
    }
    tracing::info!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint), "paired");
    announce_on_desk(state, now, NoticeKind::Connected, fingerprint, effects);
    true
}

/// Tells a computer this one arranges where it stands on this desk.
fn tell_where(state: &State, fingerprint: Fingerprint, effects: &mut Vec<Effect>) {
    let Some(placed) = state.desk.find(&ComputerId::from_fingerprint(fingerprint)) else {
        return;
    };
    if !state.connections.is_paired(fingerprint) {
        tracing::info!(name = %placed.computer.name, fingerprint = %Short(fingerprint), "asking it to place this computer too");
    }
    let message = Message::Pair {
        name: state.this_computer.name.clone(),
        os: state.this_computer.os,
        cell: placed.cell,
    };
    say(state, fingerprint, message, effects);
}

/// Takes a computer off this desk on word from it: what was captured or put in for it is let go.
fn take_off(state: &mut State, now: Timestamp, computer: &Computer, effects: &mut Vec<Effect>) {
    let fingerprint = state.connections.fingerprint_of(&computer.id);
    state.desk.remove(&computer.id);
    if let Some(fingerprint) = fingerprint {
        state.connections.unpair(fingerprint);
        control::control_lost(state, now, fingerprint, effects);
    }
    keep_desk(state, effects);
}

/// Ends the pairing from this side when this desk cannot show the computer that arranges it.
fn end(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(computer) = state.computer_on_desk(fingerprint).cloned() else {
        say(state, fingerprint, Message::Decline, effects);
        return Changed::No;
    };
    take_off(state, now, &computer, effects);
    say(state, fingerprint, Message::Unpair, effects);
    Changed::Yes
}

fn end_ask(state: &mut State, at: usize, effects: &mut Vec<Effect>) {
    let ask = state.asks.remove(at);
    say(state, ask.fingerprint, Message::Decline, effects);
}

fn say(state: &State, fingerprint: Fingerprint, message: Message, effects: &mut Vec<Effect>) {
    if let Some(connection) = state.connections.connection_to(fingerprint) {
        effects.push(Effect::Send {
            connection,
            message,
        });
    }
}
