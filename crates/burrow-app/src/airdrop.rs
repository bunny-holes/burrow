//! The notice that `AirDrop` is on while a connection goes over Wi-Fi (#100). `AirDrop`'s search for nearby devices
//! takes a Mac's one Wi-Fi radio off the network's channel now and then, and the pointer on the other computer stalls.
//! Burrow only says so; it never changes the setting.
//!
//! Every `EVERY`, while sharing with a connection standing, the core reads `AirDrop`, once the last reading is there, and
//! only while `AirDrop` is discoverable does it ask the transport which connections go over Wi-Fi. The notice shows while `AirDrop` is
//! discoverable and the newest answer found a connection that still stands on Wi-Fi.

use std::time::Duration;

use burrow_domain::Timestamp;

use crate::port::airdrop::Visibility;
use crate::port::transport::{ConnectionId, WifiCheck};
use crate::state::Phase;
use crate::{Changed, Effect, State};

/// How often `AirDrop`, and then the way out of each connection, are read again: turning `AirDrop` off, or a move to
/// Ethernet, takes the notice away within this.
const EVERY: Duration = Duration::from_secs(2);

/// What the core knows of `AirDrop` and of the connections on Wi-Fi.
pub(crate) struct AirDropWatch {
    /// Whether this computer has `AirDrop` at all. Without it nothing is ever checked.
    exists: bool,
    /// When `AirDrop` is read next, while there is a connection to watch.
    due: Option<Timestamp>,
    /// Whether a reading is still out. No other starts meanwhile, so an answer never comes after a newer one, and none
    /// pile up while the system keeps one waiting.
    reading: bool,
    visibility: Visibility,
    /// The newest Wi-Fi check asked, and the newest one whose answer was taken. An answer no newer than that is
    /// dropped, and so is one to a check asked before `AirDrop` was last found hidden.
    asked: WifiCheck,
    answered: WifiCheck,
    /// The connections the newest answer found on Wi-Fi. One that closed since is not counted.
    over_wifi: Vec<ConnectionId>,
}

impl AirDropWatch {
    pub(crate) fn new() -> Self {
        Self {
            exists: false,
            due: None,
            reading: false,
            visibility: Visibility::Hidden,
            asked: WifiCheck::default(),
            answered: WifiCheck::default(),
            over_wifi: Vec::new(),
        }
    }

    /// This computer has `AirDrop`: the core checks it from now on.
    pub(crate) fn exists(&mut self) {
        self.exists = true;
    }

    /// While a reading is out its answer wakes the core.
    pub(crate) fn wake_at(&self) -> Option<Timestamp> {
        self.due.filter(|_| !self.reading)
    }

    /// Forgets what was read, and drops the answer to any Wi-Fi check still on its way.
    fn forget_wifi(&mut self) {
        self.answered = self.asked;
        self.over_wifi.clear();
    }
}

/// Whether the window shows the notice.
pub(crate) fn notice(state: &State) -> bool {
    let watch = &state.airdrop;
    watch.visibility == Visibility::Discoverable
        && state
            .connections
            .peers()
            .any(|(id, _)| watch.over_wifi.contains(&id))
}

/// After every message: reads `AirDrop` when it is due, and forgets what was read once there is nothing to watch. A
/// connection that comes or goes is news already, so only forgetting can change what the window shows.
pub(crate) fn watch(state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) -> Changed {
    if !state.airdrop.exists {
        return Changed::No;
    }
    if is_watched(state) {
        let watch = &mut state.airdrop;
        if !watch.reading && watch.due.is_none_or(|due| now >= due) {
            effects.push(Effect::CheckAirDrop);
            watch.reading = true;
            watch.due = Some(now + EVERY);
        }
        return Changed::No;
    }
    // Nothing is due only before the first connection and once forgotten.
    if state.airdrop.due.is_none() {
        return Changed::No;
    }
    let shown = notice(state);
    let watch = &mut state.airdrop;
    watch.due = None;
    watch.visibility = Visibility::Hidden;
    watch.forget_wifi();
    changed_if(shown)
}

/// What a check of `AirDrop` read. Only while it is discoverable are the connections looked at. An answer that comes
/// once there is nothing to watch is dropped.
pub(crate) fn checked(
    state: &mut State,
    visibility: Visibility,
    effects: &mut Vec<Effect>,
) -> Changed {
    state.airdrop.reading = false;
    if !state.airdrop.exists || !is_watched(state) {
        return Changed::No;
    }
    let shown = notice(state);
    let watch = &mut state.airdrop;
    watch.visibility = visibility;
    match visibility {
        Visibility::Hidden => watch.forget_wifi(),
        Visibility::Discoverable => {
            watch.asked = watch.asked.next();
            effects.push(Effect::CheckWifi {
                check: watch.asked,
                connections: state.connections.peers().map(|(id, _)| id).collect(),
            });
        }
    }
    changed_if(shown != notice(state))
}

/// Which connections one Wi-Fi check found on Wi-Fi. An answer older than one already taken is dropped, so a slow
/// check cannot bring back a way out that has changed since; so is one that comes once there is nothing to watch.
pub(crate) fn wifi_checked(
    state: &mut State,
    check: WifiCheck,
    over_wifi: Vec<ConnectionId>,
) -> Changed {
    if !is_watched(state) {
        return Changed::No;
    }
    if check <= state.airdrop.answered {
        tracing::debug!(
            ?check,
            "a Wi-Fi check answered after a newer one, so its answer is dropped"
        );
        return Changed::No;
    }
    let shown = notice(state);
    state.airdrop.answered = check;
    state.airdrop.over_wifi = over_wifi;
    changed_if(shown != notice(state))
}

/// The user asked for `AirDrop`'s settings, from the notice: only while it shows.
pub(crate) fn open_settings(state: &State, effects: &mut Vec<Effect>) -> Changed {
    if notice(state) {
        effects.push(Effect::OpenAirDropSettings);
    }
    Changed::No
}

/// Whether there is anything to watch: `AirDrop` slows a connection only while sharing has one standing.
fn is_watched(state: &State) -> bool {
    matches!(state.phase, Phase::Sharing { .. }) && state.connections.peers().next().is_some()
}

fn changed_if(changed: bool) -> Changed {
    if changed { Changed::Yes } else { Changed::No }
}
