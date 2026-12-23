//! Pairing (`PLAN.md` §1): placing a computer on this desk asks it to place this one too. Its user types the code this
//! computer shows, and then each trusts the other. The computer whose user placed the other arranges the two: the other
//! shows it in the mirrored cell and cannot move it, only end the pairing. Every decision about pairing is made here.
//!
//! What they say: `Pair` (I placed you, in this cell; I arrange us), `Accepted` (I have you too), `Taken` (I have you
//! too, but another computer stands where you asked), `Decline` (I will not) and `Unpair` (I took you off). Two
//! computers are paired while each has the other on its desk and has heard so from it on the connection that stands.
//!
//! Neither puts a computer over another: when the cell asked for is taken, the two desks disagree, both say so, and
//! the person settles it. Only the person can say a computer with a new key is the one on the desk under an old key,
//! since a name proves nothing (#66).

use burrow_domain::{
    Arranger, Cell, Computer, ComputerId, ComputerName, Delivery, Fingerprint, Followed, Notice,
    NoticeKind, Os, PAIRING_PATIENCE, PAIRING_TRIES, PairingCode, Placed, Standing, Timestamp,
};

use crate::control;
use crate::effect::Effect;
use crate::logged::{Short, name_of, name_of_id, short_id};
use crate::port::transport::{ConnectionId, Message};
use crate::remote_desktop;
use crate::snapshot::{Disagreement, Toast};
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
    Taken {
        cell: Cell,
        by: ComputerName,
    },
    Decline,
    Unpair,
}

/// Two paired computers whose desks disagree on where they stand, as this computer knows it. One for each such computer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Unsettled {
    pub(crate) computer: ComputerId,
    pub(crate) side: Side,
}

/// Which desk keeps the two apart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    /// This one: the computer arranges the two and asks for `asked`, where another computer stands here.
    Here { asked: Cell },
    /// The other: this computer arranges the two, and the other said that where it has it in `cell`, `by` stands
    /// there.
    There { cell: Cell, by: ComputerName },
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

/// The user placed a computer from the shelf, or trusted its key: a question it asked is answered, and it is told where
/// it stands.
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
        Said::Taken { cell, by } => received_taken(state, now, fingerprint, cell, by, effects),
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

/// Shows the computer that arranges the two in the cell it asks for, mirrored, and says whether it stands there.
fn follow(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    sender: Computer,
    cell: Cell,
    effects: &mut Vec<Effect>,
) -> Changed {
    let name = sender.name.clone();
    let id = sender.id.clone();
    let before = state
        .desk
        .find(&sender.id)
        .map(|placed| (placed.cell, placed.arranger));
    let Some(followed) = state.desk.follow(sender, cell.mirrored()) else {
        tracing::info!(%name, "it arranges the two, but no cell of the desk is free: ended");
        return end(state, now, fingerprint, effects);
    };
    let stands = stands(&followed);
    let moved = before != Some((stands, Arranger::Other));
    if moved {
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
    let unsettled = answer(state, fingerprint, &id, cell, &followed, effects);
    if paired_now(state, now, fingerprint, effects) || moved || unsettled {
        Changed::Yes
    } else {
        Changed::No
    }
}

pub(crate) fn stands(followed: &Followed) -> Cell {
    match followed {
        Followed::AsAsked(cell) | Followed::Taken { stands: cell, .. } => *cell,
    }
}

/// Answers a computer that arranges the two and asked for `asked` of its desk: `Accepted` when it stands in the mirror
/// here, `Taken` when another computer does. Whether what is known of their disagreeing changed.
pub(crate) fn answer(
    state: &mut State,
    fingerprint: Fingerprint,
    id: &ComputerId,
    asked: Cell,
    followed: &Followed,
    effects: &mut Vec<Effect>,
) -> bool {
    match followed {
        Followed::AsAsked(_) => {
            say(state, fingerprint, Message::Accepted, effects);
            settled(state, id)
        }
        Followed::Taken { stands, by } => {
            let by = state
                .desk
                .find(by)
                .map_or_else(ComputerName::unnamed, |placed| placed.computer.name.clone());
            tracing::info!(name = %name_of(state, fingerprint), column = stands.column(), row = stands.row(),
                taken_by = %by,
                "the cell it asks for here is taken, so it stands elsewhere and the two desks disagree until the person moves one");
            say(
                state,
                fingerprint,
                Message::Taken { cell: asked, by },
                effects,
            );
            unsettle(
                state,
                Unsettled {
                    computer: id.clone(),
                    side: Side::Here {
                        asked: asked.mirrored(),
                    },
                },
            )
        }
    }
}

/// Keeps that two desks disagree. Whether it is news.
fn unsettle(state: &mut State, unsettled: Unsettled) -> bool {
    match state
        .unsettled
        .iter_mut()
        .find(|known| known.computer == unsettled.computer)
    {
        Some(known) if *known == unsettled => false,
        Some(known) => {
            *known = unsettled;
            true
        }
        None => {
            state.unsettled.push(unsettled);
            true
        }
    }
}

/// Forgets that the desks disagree about a computer. Whether they did.
fn settled(state: &mut State, id: &ComputerId) -> bool {
    let before = state.unsettled.len();
    state.unsettled.retain(|known| &known.computer != id);
    state.unsettled.len() != before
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
            let agrees = settled(state, &id);
            if agrees {
                tracing::info!(name = %name_of(state, fingerprint), "it stands where this desk puts it now: the two desks agree");
            }
            if paired_now(state, now, fingerprint, effects) || agrees {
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

/// It has this computer on its desk, but another computer stands where this one belongs there: it is paired as by
/// `Accepted`, and the two desks disagree while it says so of the cell this desk has it in.
fn received_taken(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    cell: Cell,
    by: ComputerName,
    effects: &mut Vec<Effect>,
) -> Changed {
    let accepted = received_accepted(state, now, fingerprint, effects);
    let id = ComputerId::from_fingerprint(fingerprint);
    let Some(placed) = state.desk.find(&id) else {
        return accepted;
    };
    if placed.arranger != Arranger::ThisComputer || placed.cell != cell {
        tracing::debug!(name = %placed.computer.name, "a cell taken that this desk does not have it in: an answer to where it was before");
        return accepted;
    }
    tracing::info!(name = %placed.computer.name, %by, column = cell.column(), row = cell.row(),
        "on its desk another computer stands where this one belongs: the two desks disagree until the person moves one");
    let unsettled = unsettle(
        state,
        Unsettled {
            computer: id,
            side: Side::There { cell, by },
        },
    );
    if unsettled { Changed::Yes } else { accepted }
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
    state.show_toast(Toast::Declined(computer));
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
/// this one in, after taking off the computer of the same name the user said it replaces; a wrong one counts, and the
/// last allowed ends the ask.
pub(crate) fn code_entered(
    state: &mut State,
    now: Timestamp,
    computer: &ComputerId,
    code: PairingCode,
    replacing: Option<&ComputerId>,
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
    if let Some(old) = replacing {
        replace(state, now, &ask.computer, old, effects);
    }
    let _ = accept(state, ask, "the right code", effects);
    Changed::Yes
}

/// The user said yes to a computer that asks, with its code or its key: it is placed in the mirror of the cell it has
/// this one in, and the two are paired. Where it stands; none when no cell of the desk is free, and then it is
/// declined.
pub(crate) fn accept(
    state: &mut State,
    ask: Ask,
    because: &str,
    effects: &mut Vec<Effect>,
) -> Option<Cell> {
    let fingerprint = ask.fingerprint;
    let name = ask.computer.name.clone();
    let id = ask.computer.id.clone();
    let Some(followed) = state.desk.follow(ask.computer, ask.cell.mirrored()) else {
        tracing::info!(%name, "{because}, but no cell of the desk is free: declined");
        keep_desk(state, effects);
        say(state, fingerprint, Message::Decline, effects);
        return None;
    };
    let cell = stands(&followed);
    tracing::info!(%name, column = cell.column(), row = cell.row(), "{because}: placed on the desk, arranged by it, paired");
    keep_desk(state, effects);
    // The user paired them just now, so that is no news to announce.
    state.connections.pair(fingerprint);
    let _ = answer(state, fingerprint, &id, ask.cell, &followed, effects);
    tell_of_this_computer(state, fingerprint, effects);
    Some(cell)
}

/// The computer on this desk that may be `computer` under a key it had before: its name and system, and no connection
/// now, since a computer that answers with its own key is another one.
pub(crate) fn namesake<'a>(state: &'a State, computer: &Computer) -> Option<&'a Placed> {
    state
        .desk
        .namesake(computer)
        .filter(|placed| !state.connections.is_connected_to(&placed.computer.id))
}

/// The user said `new` is the computer `old` was, under a new key: `old` comes off the desk and is trusted no more, so
/// `new` can take its place. Only a namesake is replaced.
pub(crate) fn replace(
    state: &mut State,
    now: Timestamp,
    new: &Computer,
    old: &ComputerId,
    effects: &mut Vec<Effect>,
) {
    let Some(old) = namesake(state, new)
        .filter(|placed| &placed.computer.id == old)
        .map(|placed| placed.computer.clone())
    else {
        tracing::info!(name = %new.name, "not replaced: the computer to replace is no longer this one's namesake on the desk");
        return;
    };
    tracing::info!(name = %new.name, old = %short_id(&old.id), new = %short_id(&new.id),
        "the user said it is the computer on the desk under a key it had before: that one comes off the desk and is trusted no more");
    state.desk.remove(&old.id);
    settled(state, &old.id);
    if let Some(fingerprint) = state.connections.fingerprint_of(&old.id) {
        state.connections.unpair(fingerprint);
        control::control_lost(state, now, fingerprint, effects);
        say(state, fingerprint, Message::Unpair, effects);
    }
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

/// After every message: what is known of desks that disagree is kept only for computers still on the desk and arranged
/// the way it says, and a computer kept out of the cell it asks for here moves there once that cell is free, which
/// it tells the computer.
pub(crate) fn settle(state: &mut State, effects: &mut Vec<Effect>) -> Changed {
    if state.unsettled.is_empty() {
        return Changed::No;
    }
    let before = state.unsettled.len();
    let desk = &state.desk;
    state.unsettled.retain(|known| {
        matches!(
            (desk.arranger_of(&known.computer), &known.side),
            (Some(Arranger::Other), Side::Here { .. })
                | (Some(Arranger::ThisComputer), Side::There { .. })
        )
    });
    let mut changed = state.unsettled.len() != before;
    while let Some((id, asked)) = state.unsettled.iter().find_map(|known| match known.side {
        Side::Here { asked } if state.desk.at(asked).is_none() => {
            Some((known.computer.clone(), asked))
        }
        Side::Here { .. } | Side::There { .. } => None,
    }) {
        settled(state, &id);
        let Some(computer) = state.desk.find(&id).map(|placed| placed.computer.clone()) else {
            continue;
        };
        if state.desk.follow(computer, asked) == Some(Followed::AsAsked(asked)) {
            tracing::info!(name = %name_of_id(state, &id), column = asked.column(), row = asked.row(),
                "the cell it asks for here is free now: it stands there, and the two desks agree");
            keep_desk(state, effects);
            if let Some(fingerprint) = state.connections.fingerprint_of(&id) {
                say(state, fingerprint, Message::Accepted, effects);
            }
        }
        changed = true;
    }
    if changed { Changed::Yes } else { Changed::No }
}

/// How the desks of this computer and `placed` disagree, for the screen.
pub(crate) fn disagreement(state: &State, placed: &Placed) -> Option<Disagreement> {
    let known = state
        .unsettled
        .iter()
        .find(|known| known.computer == placed.computer.id)?;
    match &known.side {
        Side::Here { asked } => state.desk.at(*asked).map(|by| Disagreement::Here {
            by: by.computer.clone(),
        }),
        Side::There { cell, by } => {
            (*cell == placed.cell).then(|| Disagreement::There { by: by.clone() })
        }
    }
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
    tell_of_this_computer(state, fingerprint, effects);
    announce_on_desk(state, now, NoticeKind::Connected, fingerprint, effects);
    true
}

/// Tells a computer just paired what this one can do.
fn tell_of_this_computer(state: &State, fingerprint: Fingerprint, effects: &mut Vec<Effect>) {
    if let Some(connection) = state.connections.connection_to(fingerprint) {
        effects.push(Effect::Send {
            connection,
            message: Message::Access(state.input),
        });
        remote_desktop::tell(state, connection, effects);
    }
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
