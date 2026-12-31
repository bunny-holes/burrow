//! Pairing (`PLAN.md` §1): placing a computer on this desk asks it to place this one too. Its user types the code this
//! computer shows, and then each trusts the other. The computer whose user placed the other arranges the two: the other
//! shows it in the mirrored cell and cannot move it, only end the pairing. Every decision about pairing is made here.
//!
//! What they say: `Pair` (I placed you, in this cell; I arrange us, and trust you or wait for my code), `Accepted` (I
//! trust you too), `Taken` (I trust you too, but another computer stands where you asked), `Decline` (I will not) and
//! `Unpair` (I took you off). Two computers are paired while each trusts the other and has heard so from it on the
//! connection that stands.
//!
//! Neither takes the other's word for being the computer the user means (#126): anybody can take a name and say
//! `Accepted`. A computer the user placed waits until the code shown here was typed there, which the transport proves to
//! both ends, or until the user gives its key. Until then it is on the desk, but nothing it says pairs the two, and the
//! next start does not know it.
//!
//! Neither puts a computer over another: when the cell asked for is taken, the two desks disagree, both say so, and
//! the person settles it. Only the person can say a computer with a new key is the one on the desk under an old key,
//! since a name proves nothing (#66).
//!
//! The pairing is one for every place (#135), while each place has a desk of its own. A computer trusted already, from
//! another place or from one forgotten since, needs no code to stand on this desk too: its fingerprint, which TLS proves,
//! is what the code vouched for. What the two say here is about the desk in sight. `Decline` keeps it off this one alone,
//! and `Unpair` ends the pairing at every place.

use burrow_domain::{
    Arranger, Cell, Computer, ComputerId, ComputerName, Fingerprint, Followed, NoticeKind, Os,
    PAIRING_PATIENCE, PAIRING_TRIES, PairingCode, Placed, Standing, Timestamp,
};

use crate::control;
use crate::effect::Effect;
use crate::logged::{Short, name_of, name_of_id, short_id};
use crate::news::{announce, announce_on_desk, pairing_asked};
use crate::places;
use crate::port::transport::{ConnectionId, Message, Pairing, Trust, Typed, Verdict};
use crate::remote_desktop;
use crate::snapshot::{Disagreement, Toast};
use crate::state::State;
use crate::tailscale;
use crate::update::{Changed, dial};

/// A computer that placed this one asks this one's user to place it too.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Ask {
    pub(crate) fingerprint: Fingerprint,
    /// Its id is the proved fingerprint; its name and OS are what it said of itself.
    pub(crate) computer: Computer,
    /// Where it has this computer on its desk: it goes in the mirrored cell here.
    pub(crate) cell: Cell,
    /// Whether it waits for its code to be typed here before it trusts this computer.
    pub(crate) trust: Trust,
    pub(crate) since: Timestamp,
    /// How many wrong codes the user typed so far, fewer than `PAIRING_TRIES`.
    pub(crate) wrong: u8,
    /// The code the user typed last, while the transport checks it.
    pub(crate) checking: Option<Checking>,
}

/// A typed code on its way to a verdict. The code itself is not kept.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Checking {
    connection: ConnectionId,
    /// The computer of the same name on the desk that the user said the one that asks replaces.
    replacing: Option<ComputerId>,
}

/// A computer the user placed whose code, shown here, has not been typed there yet. It is on the desk, but not trusted:
/// its name and system are only what it says of itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Waiting {
    pub(crate) computer: ComputerId,
    /// How many wrong codes were typed there so far, fewer than `PAIRING_TRIES`. Counted for as long as it waits,
    /// whatever connection they came on, so nobody gets more guesses by dialing again.
    pub(crate) wrong: u8,
}

/// What the computer at the other end of a connection said about pairing.
pub(crate) enum Said {
    Pair {
        name: ComputerName,
        os: Os,
        cell: Cell,
        trust: Trust,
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

/// The connections on which each of the two trusts the other: those to the computers on this desk, and those over
/// Tailscale.
pub(crate) fn paired(state: &State) -> impl Iterator<Item = ConnectionId> {
    let nearby = state.connections.peers();
    let nearby = nearby.filter(|(_, peer)| is_paired(state, *peer));
    let over_tailscale = &state.tailscale.connections;
    let linked = over_tailscale.peers();
    let linked = linked.filter(|(_, peer)| over_tailscale.is_paired(*peer));
    nearby.chain(linked).map(|(connection, _)| connection)
}

/// Who is at the other end of `connection`, when the two are paired on it, on this desk or over Tailscale.
pub(crate) fn paired_on(state: &State, connection: ConnectionId) -> Option<Fingerprint> {
    let over_tailscale = &state.tailscale.connections;
    let nearby = state.connections.fingerprint_on(connection);
    nearby.filter(|peer| is_paired(state, *peer)).or_else(|| {
        let linked = over_tailscale.fingerprint_on(connection);
        linked.filter(|peer| over_tailscale.is_paired(*peer))
    })
}

/// Both kinds of pairing lift message pacing (#188). Only computers on this desk share a clipboard (#185).
pub(crate) fn tell_pairing(state: &mut State, effects: &mut Vec<Effect>) {
    for (connections, paired) in [
        (&mut state.connections, Pairing::OnDesk),
        (&mut state.tailscale.connections, Pairing::Elsewhere),
    ] {
        for standing in connections.iter_mut() {
            if standing.told_paired == standing.paired {
                continue;
            }
            standing.told_paired = standing.paired;
            effects.push(Effect::SetPairing {
                connection: standing.id,
                pairing: if standing.paired {
                    paired
                } else {
                    Pairing::Unpaired
                },
            });
        }
    }
}

/// A connection stood to a computer: what this desk holds of it is said again, as nothing said on an earlier
/// connection carries over. One paired at another place alone hears nothing: this desk has no cell for it.
pub(crate) fn greet(state: &State, fingerprint: Fingerprint, effects: &mut Vec<Effect>) {
    let id = ComputerId::from_fingerprint(fingerprint);
    match state.places.desk().arranger_of(&id) {
        Some(Arranger::ThisComputer) => tell_where(state, fingerprint, effects),
        Some(Arranger::Other) => say(state, fingerprint, Message::Accepted, effects),
        None => {}
    }
}

/// Whether the computer is on this desk only because the user placed it, and its code has not been typed there yet.
/// Then it is not trusted.
pub(crate) fn waits(state: &State, id: &ComputerId) -> bool {
    state.waiting.iter().any(|waiting| &waiting.computer == id)
}

/// Whether the computer is trusted: its code was typed there or its key was given, on whichever desk that was, and the
/// pairing has not ended since. The id is only what a computer says of itself: what is trusted is the fingerprint it is
/// written from, which TLS proves on every connection.
pub(crate) fn trusts(state: &State, id: &ComputerId) -> bool {
    state.places.knows(id) && !waits(state, id)
}

/// The user placed a computer from the shelf, and it is told where it stands. It waits for its code from now on, unless it
/// was `trusted` before.
pub(crate) fn placed(state: &mut State, id: &ComputerId, trusted: bool, effects: &mut Vec<Effect>) {
    if trusted {
        tracing::info!(name = %name_of_id(state, id), "it is paired already, so it needs no code to stand here");
        places::keep(state, effects);
    } else {
        state.waiting.push(Waiting {
            computer: id.clone(),
            wrong: 0,
        });
    }
    moved(state, id, effects);
}

/// The user gave the key of a computer on this desk: it needs no code here, and is told so with where it stands.
pub(crate) fn key_given(state: &mut State, id: &ComputerId, effects: &mut Vec<Effect>) {
    wait_no_more(state, id);
    places::keep(state, effects);
    moved(state, id, effects);
}

fn wait_no_more(state: &mut State, id: &ComputerId) {
    state.waiting.retain(|waiting| &waiting.computer != id);
}

/// Whether the user may move a computer on this desk: not one that arranges the two itself.
pub(crate) fn may_move(state: &State, id: &ComputerId) -> bool {
    if state.places.desk().arranger_of(id) == Some(Arranger::Other) {
        tracing::info!(
            name = %name_of_id(state, id),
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

/// The user took back placing a computer on this desk. When this desk is all the two had, the pairing ends with it.
/// Paired before it stood here, as at another place, they stay so.
pub(crate) fn placing_undone(
    state: &mut State,
    now: Timestamp,
    id: &ComputerId,
    effects: &mut Vec<Effect>,
) -> Changed {
    let name = name_of_id(state, id).to_owned();
    let arranger = state.places.desk().arranger_of(id);
    if !state.places.take_off(id) {
        return Changed::No;
    }
    if !state.places.knows(id) {
        tracing::info!(%name, "taken off the desk");
        end_pairing(state, now, id, effects);
        return Changed::Yes;
    }
    tracing::info!(%name, "taken off this desk, and still paired from before it stood here");
    settled(state, id);
    if arranger == Some(Arranger::Other) {
        // Its user put it here and would again, so it is set aside on the shelf: then it is declined at this place.
        state.shelf.ignore(id, state.places.desk());
    }
    start_anew(state, now, id, effects);
    places::keep(state, effects);
    Changed::Yes
}

/// Closes the connection on which the two were paired at this place, and dials again. No word says "off this desk, and
/// still paired", while a new connection starts with neither having said that it shares, so both desks show the truth.
fn start_anew(state: &mut State, now: Timestamp, id: &ComputerId, effects: &mut Vec<Effect>) {
    let Some((connection, fingerprint)) = state
        .connections
        .standing_to(id)
        .map(|standing| (standing.id, standing.peer.fingerprint))
    else {
        return;
    };
    // The pointer comes home first, so the other computer is told to leave while it still listens.
    control::control_lost(state, now, fingerprint, effects);
    let _ = state.connections.close(connection);
    effects.push(Effect::CloseConnection(connection));
    dial(state, id, effects);
}

/// The user ended the pairing with a computer on this desk or elsewhere: it comes off the desk of every place.
pub(crate) fn ended_by_user(
    state: &mut State,
    now: Timestamp,
    id: &ComputerId,
    effects: &mut Vec<Effect>,
) -> Changed {
    if !state.places.knows(id) {
        return Changed::No;
    }
    tracing::info!(name = %name_of_id(state, id), "the user ended the pairing: off every desk");
    end_pairing(state, now, id, effects);
    Changed::Yes
}

/// Ends the pairing from this side: the computer is trusted no more, at no place, and is told when a connection to it
/// stands, so that it takes this one off too.
fn end_pairing(state: &mut State, now: Timestamp, id: &ComputerId, effects: &mut Vec<Effect>) {
    trust_no_more(state, now, id, effects);
    say_unpair(state, id, effects);
    places::keep(state, effects);
}

/// Tells a computer that the pairing ended, nearby or else over Tailscale. One that is reached by neither hears it once
/// it is, when it says that it trusts this computer.
fn say_unpair(state: &State, id: &ComputerId, effects: &mut Vec<Effect>) {
    let nearby = state.connections.standing_to(id);
    let standing = nearby.or_else(|| state.tailscale.connections.standing_to(id));
    if let Some(standing) = standing {
        effects.push(Effect::Send {
            connection: standing.id,
            message: Message::Unpair,
        });
    }
}

/// Takes a computer off every desk: what was captured or put in for it is let go, before it is told, so that it hears
/// `Leave` while it still listens.
fn trust_no_more(state: &mut State, now: Timestamp, id: &ComputerId, effects: &mut Vec<Effect>) {
    state.places.forget_computer(id);
    wait_no_more(state, id);
    settled(state, id);
    if let Some(fingerprint) = state.connections.fingerprint_of(id) {
        control::control_lost(state, now, fingerprint, effects);
        state.connections.unpair(fingerprint);
    }
    tailscale::trust_no_more(state, now, id);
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
        Said::Pair {
            name,
            os,
            cell,
            trust,
        } => received_pair(
            state,
            now,
            fingerprint,
            Computer {
                id: ComputerId::from_fingerprint(fingerprint),
                name,
                os,
            },
            cell,
            trust,
            effects,
        ),
        Said::Accepted => received_accepted(state, now, fingerprint, effects),
        Said::Taken { cell, by } => received_taken(state, now, fingerprint, cell, by, effects),
        Said::Decline => received_decline(state, now, fingerprint, effects),
        Said::Unpair => received_unpair(state, now, fingerprint, effects),
    }
}

/// It placed this computer and arranges the two. When each trusts the other already, it is shown where it asks.
/// Otherwise the user is asked for the code it shows, unless they set it aside.
fn received_pair(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    sender: Computer,
    cell: Cell,
    trust: Trust,
    effects: &mut Vec<Effect>,
) -> Changed {
    let waits_here = waits(state, &sender.id);
    // On a connection the two are paired on, it waits no more: it said so before it heard that its code was typed here.
    let trust = if state.connections.is_paired(fingerprint) {
        Trust::Given
    } else {
        trust
    };
    match (state.places.desk().arranger_of(&sender.id), trust) {
        (Some(_), Trust::WaitsForCode) if waits_here && state.this_fingerprint < fingerprint => {
            // The other hears the same of this one, and asks its user.
            tracing::info!(name = %sender.name, fingerprint = %Short(fingerprint),
                "each placed the other and shows a code: this one's is typed there, as its fingerprint is the smaller");
            Changed::No
        }
        // Each trusts the other already, from another place: no code is needed to stand on this desk too.
        (None, Trust::Given) if trusts(state, &sender.id) => {
            if is_ignored(state, &sender.id) {
                return decline_ignored(state, fingerprint, &sender, effects);
            }
            tracing::info!(name = %sender.name, fingerprint = %Short(fingerprint),
                "it is paired already and placed this computer here: it stands on this desk too");
            follow(state, now, fingerprint, sender, cell, effects)
        }
        (None, _) | (Some(_), Trust::WaitsForCode) => {
            if waits_here {
                tracing::info!(name = %sender.name, fingerprint = %Short(fingerprint),
                    "each placed the other and shows a code: its code is typed here, as its fingerprint is the smaller");
                state.places.take_off(&sender.id);
                wait_no_more(state, &sender.id);
            }
            ask(state, now, fingerprint, sender, cell, trust, effects)
        }
        (Some(_), Trust::Given) if waits_here => {
            tracing::debug!(name = %sender.name, "it trusts this computer, which still waits for its code");
            Changed::No
        }
        (Some(Arranger::Other), Trust::Given) => {
            follow(state, now, fingerprint, sender, cell, effects)
        }
        (Some(Arranger::ThisComputer), Trust::Given) if state.this_fingerprint < fingerprint => {
            // Both arrange, as two desks kept by an earlier build do: the smaller fingerprint does, and the other
            // follows when it hears this one's `Pair`, said when the connection stood.
            tracing::info!(name = %sender.name, fingerprint = %Short(fingerprint),
                "both computers arrange the two: this one keeps arranging, as its fingerprint is the smaller");
            Changed::No
        }
        (Some(Arranger::ThisComputer), Trust::Given) => {
            tracing::info!(name = %sender.name, fingerprint = %Short(fingerprint),
                "both computers arrange the two: it does, as its fingerprint is the smaller, so its desk is followed");
            follow(state, now, fingerprint, sender, cell, effects)
        }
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
    // It trusts this computer by now, so it needs no code any more.
    let asked = state.asks.len();
    state.asks.retain(|ask| ask.fingerprint != fingerprint);
    let answered = state.asks.len() != asked;
    let before = state
        .places
        .desk()
        .find(&sender.id)
        .map(|placed| (placed.cell, placed.arranger));
    let Some(followed) = state.places.follow(sender, cell.mirrored()) else {
        // Only one that is not on the desk yet can find it full.
        tracing::info!(%name, "it arranges the two, but no cell of the desk is free: declined");
        say(state, fingerprint, Message::Decline, effects);
        return if answered { Changed::Yes } else { Changed::No };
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
        places::keep(state, effects);
    }
    let unsettled = answer(state, fingerprint, &id, cell, &followed, effects);
    if paired_now(state, now, fingerprint, effects) || moved || unsettled || answered {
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
                .places
                .desk()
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
    match state.places.desk().arranger_of(&id) {
        Some(_) if waits(state, &id) => {
            tracing::warn!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint),
                "it says its user accepted, but the code shown here was not typed there: not paired");
            Changed::No
        }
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
            state.places.set_arranger(&id, Arranger::ThisComputer);
            places::keep(state, effects);
            tell_where(state, fingerprint, effects);
            Changed::Yes
        }
        Some(Arranger::Other) => Changed::No,
        None if trusts(state, &id) => {
            // Its card there shows this computer offline, which it is for sharing. To say more would end the pairing.
            tracing::info!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint),
                "it has this computer on its desk here, and this one has it at another place alone: nothing is shared until the user places it");
            Changed::No
        }
        None => {
            tracing::info!(fingerprint = %Short(fingerprint), "it has this computer on its desk, but this one does not know it: told to take it off");
            say(state, fingerprint, Message::Unpair, effects);
            Changed::No
        }
    }
}

/// It trusts this computer, but another computer stands where this one belongs there: it is paired as by `Accepted`, and
/// the two desks disagree while it says so of the cell this desk has it in.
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
    let desk = state.places.desk();
    let Some(placed) = desk.find(&id).filter(|_| !waits(state, &id)) else {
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

/// It will not place this computer here, so it comes off this desk and the user is told. Paired at another place too, it
/// stays so there.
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
    if state.places.desk().arranger_of(&computer.id) != Some(Arranger::ThisComputer)
        || state.connections.is_paired(fingerprint)
    {
        tracing::debug!(name = %computer.name, "declined by a computer that is not waiting: ignored");
        return Changed::No;
    }
    tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "it declined to place this computer: taken off the desk");
    declined(state, now, computer, effects);
    Changed::Yes
}

/// A computer the user placed comes off this desk without having been paired here, and the user is told.
fn declined(state: &mut State, now: Timestamp, computer: Computer, effects: &mut Vec<Effect>) {
    state.places.take_off(&computer.id);
    wait_no_more(state, &computer.id);
    settled(state, &computer.id);
    if let Some(fingerprint) = state.connections.fingerprint_of(&computer.id) {
        state.connections.unpair(fingerprint);
        control::control_lost(state, now, fingerprint, effects);
    }
    places::keep(state, effects);
    state.show_toast(Toast::Declined(computer));
}

/// It ended the pairing, so it comes off every desk here too and the user is told: right after the start as well, as that
/// is when this computer hears of a pairing that ended while it was away.
pub(crate) fn received_unpair(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> Changed {
    let asked = state.asks.len();
    state.asks.retain(|ask| ask.fingerprint != fingerprint);
    let Some(computer) = known(state, fingerprint) else {
        return if state.asks.len() == asked {
            Changed::No
        } else {
            Changed::Yes
        };
    };
    tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "it ended the pairing: off every desk");
    announce(
        state,
        now,
        NoticeKind::PairingEnded,
        computer.clone(),
        effects,
    );
    trust_no_more(state, now, &computer.id, effects);
    places::keep(state, effects);
    Changed::Yes
}

/// The computer with this proved fingerprint, on the desk in sight or paired at another place.
pub(crate) fn known(state: &State, fingerprint: Fingerprint) -> Option<Computer> {
    let elsewhere = || {
        let mut elsewhere = state.places.elsewhere().into_iter();
        elsewhere
            .find(|(computer, _)| computer.id.is_fingerprint(fingerprint))
            .map(|(computer, _)| computer.clone())
    };
    state
        .computer_on_desk(fingerprint)
        .cloned()
        .or_else(elsewhere)
}

/// The user typed a code for a computer that asks: the transport holds it against the one that computer shows. One code
/// at a time, so another typed before the verdict is left out.
pub(crate) fn code_entered(
    state: &mut State,
    computer: &ComputerId,
    code: PairingCode,
    replacing: Option<ComputerId>,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(ask) = state
        .asks
        .iter_mut()
        .find(|ask| &ask.computer.id == computer)
    else {
        return Changed::No;
    };
    let Some(connection) = state.connections.connection_to(ask.fingerprint) else {
        return Changed::No;
    };
    // A verdict for a connection that was replaced meanwhile never comes.
    if ask
        .checking
        .as_ref()
        .is_some_and(|checking| checking.connection == connection)
    {
        return Changed::No;
    }
    ask.checking = Some(Checking {
        connection,
        replacing,
    });
    // The code goes nowhere but there: it is something the user typed, and never logged.
    effects.push(Effect::CheckCode { connection, code });
    Changed::No
}

/// The transport held a code typed on one end of a connection against the one the other shows.
pub(crate) fn code_checked(
    state: &mut State,
    now: Timestamp,
    connection: ConnectionId,
    typed: Typed,
    verdict: Verdict,
    effects: &mut Vec<Effect>,
) -> Changed {
    match typed {
        Typed::Here => typed_here(state, now, connection, verdict, effects),
        Typed::There => state
            .connections
            .fingerprint_on(connection)
            .map_or(Changed::No, |fingerprint| {
                typed_there(state, now, fingerprint, verdict, effects)
            }),
    }
}

/// The verdict on the code the user typed for a computer that asks. The right one places that computer in the mirror of
/// the cell it has this one in, after taking off the computer of the same name the user said it replaces; a wrong one
/// counts, and the last allowed ends the ask.
fn typed_here(
    state: &mut State,
    now: Timestamp,
    connection: ConnectionId,
    verdict: Verdict,
    effects: &mut Vec<Effect>,
) -> Changed {
    let Some(at) = state.asks.iter().position(|ask| {
        ask.checking
            .as_ref()
            .is_some_and(|checking| checking.connection == connection)
    }) else {
        tracing::debug!(
            ?connection,
            "a verdict on a code nobody asks for any more: left out"
        );
        return Changed::No;
    };
    if verdict == Verdict::Wrong {
        let ask = &mut state.asks[at];
        ask.checking = None;
        ask.wrong += 1;
        if ask.wrong >= PAIRING_TRIES {
            tracing::info!(name = %ask.computer.name, "{PAIRING_TRIES} wrong codes: declined");
            end_ask(state, at, effects);
        } else {
            tracing::info!(name = %ask.computer.name, tries_left = PAIRING_TRIES - ask.wrong, "a wrong code");
        }
        return Changed::Yes;
    }
    let mut ask = state.asks.remove(at);
    let replaced = ask.checking.take().and_then(|checking| checking.replacing);
    if let Some(old) = replaced {
        replace(state, now, &ask.computer, &old, effects);
    }
    let _ = accept(state, &ask, "the right code", effects);
    Changed::Yes
}

/// The verdict on the code shown here, which somebody typed on the other computer. The right one proves that it is the
/// computer in front of the user, so it is trusted from now on; the two are paired once it says `Accepted`. The last
/// wrong one allowed takes it off the desk.
fn typed_there(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    verdict: Verdict,
    effects: &mut Vec<Effect>,
) -> Changed {
    let id = ComputerId::from_fingerprint(fingerprint);
    let Some(waiting) = state
        .waiting
        .iter_mut()
        .find(|waiting| waiting.computer == id)
    else {
        // With its key given, only the other computer needs a code, so only that one counts the wrong ones.
        tracing::debug!(fingerprint = %Short(fingerprint), "a code was typed there that this computer does not wait for");
        if verdict == Verdict::Wrong {
            expect_code(state, fingerprint, effects);
        }
        return Changed::No;
    };
    if verdict == Verdict::Right {
        wait_no_more(state, &id);
        tracing::info!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint), "the code shown here was typed there: it is trusted");
        places::keep(state, effects);
        return Changed::No;
    }
    waiting.wrong += 1;
    let wrong = waiting.wrong;
    tracing::info!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint), wrong, "a wrong code was typed there");
    if wrong < PAIRING_TRIES {
        expect_code(state, fingerprint, effects);
        return Changed::No;
    }
    if let Some(computer) = state.computer_on_desk(fingerprint).cloned() {
        tracing::info!(name = %computer.name, "{PAIRING_TRIES} wrong codes: taken off the desk");
        // Its question ends too, however many tries it thinks are left.
        say(state, fingerprint, Message::Unpair, effects);
        declined(state, now, computer, effects);
    }
    Changed::Yes
}

/// The user said yes to a computer that asks, and it trusts this one: it is placed in the mirror of the cell it has this
/// one in, and the two are paired. Where it stands; none when no cell of the desk is free, and then it is declined.
fn accept(state: &mut State, ask: &Ask, because: &str, effects: &mut Vec<Effect>) -> Option<Cell> {
    let followed = follow_asked(state, ask, because, effects)?;
    // The user paired them just now, so that is no news to announce.
    state.connections.pair(ask.fingerprint);
    let _ = answer(
        state,
        ask.fingerprint,
        &ask.computer.id,
        ask.cell,
        &followed,
        effects,
    );
    tell_of_this_computer(state, ask.fingerprint, effects);
    Some(stands(&followed))
}

/// The user gave the key of the computer that asks at `at`, which places it as the right code would. When it still waits
/// for its code, its question stays, since only the code proves this computer to it, and the two are not paired yet.
/// Where it stands; none when no cell of the desk is free, and then it is declined.
pub(crate) fn accept_by_key(
    state: &mut State,
    at: usize,
    effects: &mut Vec<Effect>,
) -> Option<Cell> {
    let ask = state.asks.remove(at);
    match ask.trust {
        Trust::Given => accept(state, &ask, "its key is trusted", effects),
        Trust::WaitsForCode => {
            let followed = follow_asked(state, &ask, "its key is trusted", effects)?;
            state.asks.insert(at, ask);
            Some(stands(&followed))
        }
    }
}

/// Puts a computer that asks on the desk, trusted, in the mirror of the cell it has this one in. None when no cell is
/// free, and then it is declined.
fn follow_asked(
    state: &mut State,
    ask: &Ask,
    because: &str,
    effects: &mut Vec<Effect>,
) -> Option<Followed> {
    let name = &ask.computer.name;
    let Some(followed) = state
        .places
        .follow(ask.computer.clone(), ask.cell.mirrored())
    else {
        tracing::info!(%name, "{because}, but no cell of the desk is free: declined");
        places::keep(state, effects);
        say(state, ask.fingerprint, Message::Decline, effects);
        return None;
    };
    let cell = stands(&followed);
    tracing::info!(%name, column = cell.column(), row = cell.row(), "{because}: on the desk, arranged by it");
    places::keep(state, effects);
    Some(followed)
}

/// The computer on this desk that may be `computer` under a key it had before: its name and system, and no connection
/// now, nearby or not, since a computer that answers with its own key is another one.
pub(crate) fn namesake<'a>(state: &'a State, computer: &Computer) -> Option<&'a Placed> {
    state.places.desk().namesake(computer).filter(|placed| {
        let id = &placed.computer.id;
        !state.connections.is_connected_to(id) && !state.tailscale.connections.is_connected_to(id)
    })
}

/// The user said `new` is the computer `old` was, under a new key: `old` comes off every desk and is trusted no more, so
/// `new` can take its place on this one. Only a namesake is replaced.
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
    trust_no_more(state, now, &old.id, effects);
    say_unpair(state, &old.id, effects);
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
    let desk = state.places.desk();
    state.unsettled.retain(|known| {
        matches!(
            (desk.arranger_of(&known.computer), &known.side),
            (Some(Arranger::Other), Side::Here { .. })
                | (Some(Arranger::ThisComputer), Side::There { .. })
        )
    });
    let mut changed = state.unsettled.len() != before;
    while let Some((id, asked)) = state.unsettled.iter().find_map(|known| match known.side {
        Side::Here { asked } if state.places.desk().at(asked).is_none() => {
            Some((known.computer.clone(), asked))
        }
        Side::Here { .. } | Side::There { .. } => None,
    }) {
        settled(state, &id);
        let placed = state.places.desk().find(&id);
        let Some(computer) = placed.map(|placed| placed.computer.clone()) else {
            continue;
        };
        if state.places.follow(computer, asked) == Some(Followed::AsAsked(asked)) {
            tracing::info!(name = %name_of_id(state, &id), column = asked.column(), row = asked.row(),
                "the cell it asks for here is free now: it stands there, and the two desks agree");
            places::keep(state, effects);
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
        Side::Here { asked } => state.places.desk().at(*asked).map(|by| Disagreement::Here {
            by: by.computer.clone(),
        }),
        Side::There { cell, by } => {
            (*cell == placed.cell).then(|| Disagreement::There { by: by.clone() })
        }
    }
}

/// Whether the user set the computer aside on the shelf.
fn is_ignored(state: &State, id: &ComputerId) -> bool {
    state
        .shelf
        .find(id, state.places.desk())
        .is_some_and(|on_shelf| on_shelf.standing == Standing::Ignored)
}

fn decline_ignored(
    state: &State,
    fingerprint: Fingerprint,
    computer: &Computer,
    effects: &mut Vec<Effect>,
) -> Changed {
    tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "it placed this computer, but the user ignored it: declined");
    say(state, fingerprint, Message::Decline, effects);
    Changed::No
}

fn ask(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    computer: Computer,
    cell: Cell,
    trust: Trust,
    effects: &mut Vec<Effect>,
) -> Changed {
    if is_ignored(state, &computer.id) {
        return decline_ignored(state, fingerprint, &computer, effects);
    }
    if let Some(asking) = state
        .asks
        .iter_mut()
        .find(|ask| ask.fingerprint == fingerprint)
    {
        // It moved this computer while asking, or its user gave this one's key: the answer goes by what it says now.
        asking.cell = cell;
        asking.trust = trust;
        return Changed::No;
    }
    tracing::info!(name = %computer.name, fingerprint = %Short(fingerprint), "it placed this computer: asking the user for the code it shows");
    pairing_asked(state, now, computer.clone(), effects);
    state.asks.push(Ask {
        fingerprint,
        computer,
        cell,
        trust,
        since: now,
        wrong: 0,
        checking: None,
    });
    Changed::Yes
}

/// The two are paired on the connection that stands, unless the other still waits for its code: then nothing it says
/// makes it trusted. The first time on it, a computer this one arranges is announced as connected: its user typed the
/// code, or it came back. Whether it was new.
fn paired_now(
    state: &mut State,
    now: Timestamp,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) -> bool {
    if waits(state, &ComputerId::from_fingerprint(fingerprint))
        || !state.connections.pair(fingerprint)
    {
        return false;
    }
    // Each trusts the other, so no code is asked for any more.
    state.asks.retain(|ask| ask.fingerprint != fingerprint);
    tracing::info!(name = %name_of(state, fingerprint), fingerprint = %Short(fingerprint), "paired");
    tell_of_this_computer(state, fingerprint, effects);
    announce_on_desk(state, now, NoticeKind::Connected, fingerprint, effects);
    true
}

/// Tells a computer just paired what this one can do, and where it answers when the two are apart.
fn tell_of_this_computer(state: &State, fingerprint: Fingerprint, effects: &mut Vec<Effect>) {
    if let Some(connection) = state.connections.connection_to(fingerprint) {
        effects.push(Effect::Send {
            connection,
            message: Message::Access(state.input_access()),
        });
        remote_desktop::tell(state, connection, effects);
        tailscale::tell_way(state, connection, effects);
    }
}

/// Expects a code on the other computer while the window shows this one's for it, one at a time: each wrong one is
/// counted before the next has a verdict, and a computer the user has not placed gets none, or it could try them all
/// ahead.
fn expect_code(state: &State, fingerprint: Fingerprint, effects: &mut Vec<Effect>) {
    let id = ComputerId::from_fingerprint(fingerprint);
    let shown = state.places.desk().arranger_of(&id) == Some(Arranger::ThisComputer)
        && !state.connections.is_paired(fingerprint);
    if let Some(connection) = state.connections.connection_to(fingerprint)
        && shown
    {
        effects.push(Effect::ExpectCode(connection));
    }
}

/// Tells a computer this one arranges where it stands on this desk, and whether it is trusted already.
fn tell_where(state: &State, fingerprint: Fingerprint, effects: &mut Vec<Effect>) {
    let id = ComputerId::from_fingerprint(fingerprint);
    let Some(placed) = state.places.desk().find(&id) else {
        return;
    };
    let trust = if waits(state, &id) {
        Trust::WaitsForCode
    } else {
        Trust::Given
    };
    if !state.connections.is_paired(fingerprint) {
        tracing::info!(name = %placed.computer.name, fingerprint = %Short(fingerprint), "asking it to place this computer too");
    }
    expect_code(state, fingerprint, effects);
    let message = Message::Pair {
        name: state.this_computer.name.clone(),
        os: state.this_computer.os,
        cell: placed.cell,
        trust,
    };
    say(state, fingerprint, message, effects);
}

fn end_ask(state: &mut State, at: usize, effects: &mut Vec<Effect>) {
    let ask = state.asks.remove(at);
    say(state, ask.fingerprint, Message::Decline, effects);
    // One that is on this desk from before takes this computer off its own now. So it hears again what this desk says.
    greet(state, ask.fingerprint, effects);
}

fn say(state: &State, fingerprint: Fingerprint, message: Message, effects: &mut Vec<Effect>) {
    if let Some(connection) = state.connections.connection_to(fingerprint) {
        effects.push(Effect::Send {
            connection,
            message,
        });
    }
}
