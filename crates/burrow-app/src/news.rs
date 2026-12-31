//! What is announced, when, and where it shows. News of computers that come and go is held for a moment first (#157):
//! what several do at once is one notice, and what is taken back meanwhile, as when a connection drops and is back, is
//! none. What somebody did on purpose is told at once.

use std::collections::VecDeque;

use burrow_domain::{
    Computer, ComputerId, Delivery, Fingerprint, Notice, NoticeKind, PAIRING_ASK_PAUSE,
    SHELF_CAPACITY, Standing, Timestamp, is_startup_burst,
};

use crate::effect::Effect;
use crate::snapshot::WindowNotice;
use crate::state::{Phase, State};
use crate::update::Changed;

/// How many computers found nearby are remembered: a few shelves of them, so that a hostile network cannot grow this
/// without bound.
const KNOWN_CAPACITY: usize = 4 * SHELF_CAPACITY;

#[derive(Default)]
pub(crate) struct News {
    /// What is held, one piece for each computer.
    held: Vec<Held>,
    /// The computers found nearby while the app runs, the last at the end. One of them that left and is back is no news.
    known: VecDeque<ComputerId>,
    /// When an OS notification for a pairing ask last went out.
    last_pairing_asked: Option<Timestamp>,
}

struct Held {
    kind: NoticeKind,
    computer: Computer,
    tell_at: Timestamp,
}

impl News {
    /// When the next of it is told.
    pub(crate) fn wake_at(&self) -> Option<Timestamp> {
        self.held.iter().map(|held| held.tell_at).min()
    }

    /// Holds this news in place of what is held of the same computer, or neither when it takes that back.
    fn hold(&mut self, kind: NoticeKind, computer: Computer, tell_at: Timestamp) {
        let before = self
            .held
            .iter()
            .position(|held| held.computer.id == computer.id)
            .map(|at| self.held.remove(at));
        if before.is_some_and(|before| kind.takes_back(before.kind)) {
            return;
        }
        self.held.push(Held {
            kind,
            computer,
            tell_at,
        });
    }

    /// Forgets what is held, so that it is never told.
    pub(crate) fn drop_held(&mut self) {
        self.held.clear();
    }

    fn know(&mut self, id: &ComputerId) {
        if self.known.contains(id) {
            return;
        }
        if self.known.len() >= KNOWN_CAPACITY {
            self.known.pop_front();
        }
        self.known.push_back(id.clone());
    }

    /// The kind of news that is due, and every computer it is held of: what came after the first is told with it.
    fn take_due(&mut self, now: Timestamp) -> Option<(NoticeKind, Vec<Computer>)> {
        let kind = self.held.iter().find(|held| held.tell_at <= now)?.kind;
        let due = self.held.extract_if(.., |held| held.kind == kind);
        Some((kind, due.map(|held| held.computer).collect()))
    }
}

/// News of a computer that came on the shelf, unless it was there before. One on the desk is told as connected once its
/// connection stands.
pub(crate) fn found_nearby(
    state: &mut State,
    now: Timestamp,
    computer: Computer,
    effects: &mut Vec<Effect>,
) {
    if is_quiet(state.phase, now) || state.places.desk().holds(&computer.id) {
        state.news.know(&computer.id);
    } else if !state.news.known.contains(&computer.id) {
        announce(state, now, NoticeKind::FoundNearby, computer, effects);
    }
}

/// News about a computer on the desk: it connected, or it dropped off. A computer not on the desk is not news, since
/// its connection is not trusted (`PLAN.md` §0), and neither is the burst that follows starting.
pub(crate) fn announce_on_desk(
    state: &mut State,
    now: Timestamp,
    kind: NoticeKind,
    fingerprint: Fingerprint,
    effects: &mut Vec<Effect>,
) {
    if is_quiet(state.phase, now) {
        return;
    }
    let Some(computer) = state.computer_on_desk(fingerprint).cloned() else {
        return;
    };
    announce(state, now, kind, computer, effects);
}

/// Tells the OS that a computer asks to pair when the window is not active, at most once every `PAIRING_ASK_PAUSE`
/// (#188). The question still stands in the window.
pub(crate) fn pairing_asked(
    state: &mut State,
    now: Timestamp,
    computer: Computer,
    effects: &mut Vec<Effect>,
) {
    if state.window.delivery() != Delivery::Os {
        return;
    }
    if state
        .news
        .last_pairing_asked
        .is_some_and(|last| now.since(last) < PAIRING_ASK_PAUSE)
    {
        return;
    }
    state.news.last_pairing_asked = Some(now);
    effects.push(Effect::Notify(Notice::of(
        NoticeKind::PairingAsked,
        computer,
    )));
}

/// Tells the news, now or once it was held.
pub(crate) fn announce(
    state: &mut State,
    now: Timestamp,
    kind: NoticeKind,
    computer: Computer,
    effects: &mut Vec<Effect>,
) {
    match kind.held_for() {
        Some(held_for) => state.news.hold(kind, computer, now + held_for),
        None => deliver(state, Notice::of(kind, computer), effects),
    }
}

/// Tells what was held long enough, where it is still so. Whether the window shows something new.
pub(crate) fn tell(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    let shown = state.notices_shown;
    while let Some((kind, mut computers)) = state.news.take_due(now) {
        if kind == NoticeKind::FoundNearby {
            // One that left again was not told of, so it is news when it is back.
            computers.retain(|computer| is_on_shelf(state, &computer.id));
            for computer in &computers {
                state.news.know(&computer.id);
            }
        }
        computers.retain(|computer| is_still_so(state, kind, &computer.id));
        let mut computers = computers.into_iter();
        let Some(computer) = computers.next() else {
            continue;
        };
        let notice = Notice {
            kind,
            computer,
            others: computers.len(),
        };
        deliver(state, notice, effects);
    }
    if state.notices_shown == shown {
        Changed::No
    } else {
        Changed::Yes
    }
}

fn is_on_shelf(state: &State, id: &ComputerId) -> bool {
    state
        .shelf
        .heard()
        .iter()
        .any(|nearby| nearby.computer.id == *id)
}

/// The user may have placed, ignored or removed the computer while its news was held, or paired with it again, which is
/// no news of its own.
fn is_still_so(state: &State, kind: NoticeKind, id: &ComputerId) -> bool {
    let desk = state.places.desk();
    let standing = state.connections.standing_to(id);
    let is_paired = standing.is_some_and(|kept| kept.paired);
    match kind {
        NoticeKind::FoundNearby => state
            .shelf
            .find(id, desk)
            .is_some_and(|on_shelf| on_shelf.standing == Standing::New),
        NoticeKind::Connected => desk.holds(id) && is_paired,
        NoticeKind::Disconnected => desk.holds(id) && !is_paired,
        NoticeKind::ClipboardTooBig | NoticeKind::PairingAsked | NoticeKind::PairingEnded => {
            desk.holds(id)
        }
    }
}

fn deliver(state: &mut State, notice: Notice, effects: &mut Vec<Effect>) {
    match state.window.delivery() {
        Delivery::InWindow => {
            state.notices_shown += 1;
            state.notice = Some(WindowNotice {
                number: state.notices_shown,
                notice,
            });
        }
        Delivery::Os => effects.push(Effect::Notify(notice)),
    }
}

/// Right after starting, every computer nearby answers at once: none of that is news.
fn is_quiet(phase: Phase, now: Timestamp) -> bool {
    match phase {
        Phase::Sharing { since } => is_startup_burst(since, now),
        Phase::NotStarted(_) | Phase::Stopped | Phase::Over(_) => true,
    }
}
