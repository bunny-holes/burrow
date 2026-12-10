use burrow_domain::{Delivery, Heard, Nearby, Notice, NoticeKind, Timestamp, is_startup_burst};

use crate::effect::Effect;
use crate::msg::Msg;
use crate::snapshot::{DiscoveryStatus, WindowNotice};
use crate::state::{Phase, State};

/// Whether the screen has something new to show.
#[must_use]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Changed {
    Yes,
    No,
}

/// Every decision the app makes. `now` is the only time it knows; what it wants done goes into `effects`.
pub fn update(state: &mut State, now: Timestamp, msg: Msg, effects: &mut Vec<Effect>) -> Changed {
    if state.has_quit() {
        return Changed::No;
    }
    match msg {
        Msg::Started => start(state, now, effects),
        Msg::NearbyHeard(nearby) => hear(state, now, nearby, effects),
        Msg::NearbyGone(id) => changed_if(state.shelf.lose(&id)),
        // The user's own doing: no notice and no effect (design/PLAN.md).
        Msg::Ignore(id) => changed_if(state.shelf.ignore(&id)),
        Msg::Restore(id) => changed_if(state.shelf.restore(&id)),
        Msg::DiscoveryFailed(error) => {
            tracing::warn!(%error, "looking nearby stopped");
            state.discovery = DiscoveryStatus::Failed(error);
            Changed::Yes
        }
        Msg::WindowFocus(focus) => {
            state.window = focus;
            Changed::No
        }
        Msg::Quit => {
            state.phase = Phase::Quit;
            effects.push(Effect::StopDiscovery);
            Changed::No
        }
    }
}

fn start(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    if state.phase != Phase::NotStarted {
        return Changed::No;
    }
    state.phase = Phase::Running { since: now };
    state.discovery = DiscoveryStatus::Looking;
    effects.push(Effect::StartDiscovery(state.this_computer.clone()));
    Changed::Yes
}

fn hear(state: &mut State, now: Timestamp, nearby: Nearby, effects: &mut Vec<Effect>) -> Changed {
    let computer = nearby.computer.clone();
    match state.shelf.hear(nearby) {
        Heard::Added => {
            if !is_quiet(state.phase, now) {
                let notice = Notice {
                    kind: NoticeKind::FoundNearby,
                    computer,
                };
                announce(state, notice, effects);
            }
            Changed::Yes
        }
        Heard::Updated | Heard::AddedIgnored => Changed::Yes,
        Heard::Unchanged | Heard::ThisComputer => Changed::No,
        Heard::Full => {
            tracing::info!(name = %computer.name, "the shelf is full, so this computer stays off it");
            Changed::No
        }
    }
}

/// Right after starting, every computer nearby answers at once: none of that is news.
fn is_quiet(phase: Phase, now: Timestamp) -> bool {
    match phase {
        Phase::Running { since } => is_startup_burst(since, now),
        Phase::NotStarted | Phase::Quit => true,
    }
}

fn announce(state: &mut State, notice: Notice, effects: &mut Vec<Effect>) {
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

fn changed_if(changed: bool) -> Changed {
    if changed { Changed::Yes } else { Changed::No }
}
