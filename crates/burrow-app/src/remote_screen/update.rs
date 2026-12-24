//! Every decision of the window. A screen is opened only at the address and with the certificate that the other
//! computer's own Burrow gave over the paired connection, and nobody is signed in anywhere else.

use std::time::Duration;

use burrow_domain::{KeyCode, Press, Timestamp};

use super::state::{Down, Phase, State, There, Trouble};
use super::{Effect, Msg};
use crate::port::remote_screen::{End, Event, Host, Pointer, ScreenInput, SignIn};
use crate::snapshot::CertificateThere;
use crate::update::Changed;

/// How long the other computer has to say what its Remote Desktop shows. It reads that by connecting to itself.
const SAYS_WITHIN: Duration = Duration::from_secs(10);

/// Together they give the keyboard back, as they do wherever Burrow has it.
const GIVE_BACK: [KeyCode; 4] = [
    KeyCode::LEFT_CONTROL,
    KeyCode::LEFT_SHIFT,
    KeyCode::LEFT_ALT,
    KeyCode::LEFT_META,
];

pub fn update(state: &mut State, now: Timestamp, msg: Msg, effects: &mut Vec<Effect>) -> Changed {
    match msg {
        Msg::Desk(there) => desk(state, there, effects),
        Msg::SignIn(sign_in) => sign_in_there(state, now, sign_in, effects),
        Msg::PutIn(input) => put_in(state, input, effects),
        Msg::Typing(typing) => self::typing(state, typing, effects),
        Msg::CtrlAltDel => {
            ctrl_alt_del(state, effects);
            Changed::No
        }
        Msg::Room(room) => {
            if room != state.room {
                state.room = room;
                if matches!(state.phase, Phase::Connecting | Phase::Open { .. }) {
                    effects.push(Effect::Resize(room));
                }
            }
            Changed::No
        }
        Msg::Screen(event) => screen(state, event, effects),
        Msg::Woke => match state.phase {
            Phase::Waiting { until, .. } if now >= until => {
                // Whatever became of the question, the next try asks it again.
                state.asked = false;
                asks_again(state, Trouble::NoCertificate)
            }
            _ => Changed::No,
        },
        Msg::Close => {
            effects.push(Effect::Close);
            state.phase = Phase::Closed;
            Changed::No
        }
    }
}

fn desk(state: &mut State, there: There, effects: &mut Vec<Effect>) -> Changed {
    if there == state.there {
        return Changed::No;
    }
    let is_first = state.there == There::UNKNOWN;
    state.there = there;
    // The question arrived, or went with the connection it was for.
    if there.certificate != CertificateThere::NotAsked || there.address.is_none() {
        state.asked = false;
    }
    if matches!(state.phase, Phase::Waiting { .. }) {
        go_on(state, effects);
    } else if is_first {
        // The user reads and types for a while, and the answer is there when they are done.
        ask(state, effects);
    }
    Changed::Yes
}

/// The user said who signs in: it goes on once it is known how to know the other computer.
fn sign_in_there(
    state: &mut State,
    now: Timestamp,
    sign_in: SignIn,
    effects: &mut Vec<Effect>,
) -> Changed {
    if !matches!(state.phase, Phase::Asking { .. }) {
        return Changed::No;
    }
    if state.there.address.is_none() {
        return asks_again(state, Trouble::NotConnected);
    }
    state.phase = Phase::Waiting {
        sign_in,
        until: now + SAYS_WITHIN,
    };
    go_on(state, effects);
    Changed::Yes
}

/// Opens the screen when everything for it is there, and asks for what is not.
fn go_on(state: &mut State, effects: &mut Vec<Effect>) {
    let There {
        address: Some(address),
        certificate,
        ..
    } = state.there
    else {
        // Its connection broke. Another may stand before the time is over.
        return;
    };
    match certificate {
        CertificateThere::Said(Some(certificate)) => {
            let Phase::Waiting { sign_in, .. } =
                std::mem::replace(&mut state.phase, Phase::Connecting)
            else {
                return;
            };
            tracing::info!(name = %state.computer.name, %address, "opening its screen");
            effects.push(Effect::Open {
                host: Host {
                    address,
                    certificate,
                },
                sign_in,
                size: state.room,
            });
        }
        CertificateThere::Said(None) => {
            state.phase = Phase::Asking {
                trouble: Some(Trouble::NoCertificate),
            };
            // For the next try.
            ask(state, effects);
        }
        CertificateThere::NotAsked => ask(state, effects),
        CertificateThere::Asked => {}
    }
}

/// Asks for the certificate through the desk's core, once until it says that it asks.
fn ask(state: &mut State, effects: &mut Vec<Effect>) {
    if state.there.address.is_some()
        && state.there.certificate != CertificateThere::Asked
        && !state.asked
    {
        state.asked = true;
        effects.push(Effect::AskDesk);
    }
}

fn asks_again(state: &mut State, trouble: Trouble) -> Changed {
    tracing::info!(name = %state.computer.name, ?trouble, "no screen of it");
    state.phase = Phase::Asking {
        trouble: Some(trouble),
    };
    state.typing = false;
    state.down.clear();
    Changed::Yes
}

fn screen(state: &mut State, event: Event, effects: &mut Vec<Effect>) -> Changed {
    match (event, &mut state.phase) {
        (Event::SignedIn, phase @ Phase::Connecting) => {
            *phase = Phase::Open {
                picture: None,
                pointer: Pointer::Arrow,
            };
            Changed::No
        }
        (Event::Shows(shown), Phase::Open { picture, .. }) => {
            *picture = Some(shown);
            Changed::Yes
        }
        (Event::Points(shape), Phase::Open { pointer, picture }) => {
            *pointer = shape;
            if picture.is_some() {
                Changed::Yes
            } else {
                Changed::No
            }
        }
        (Event::Ended(end), Phase::Connecting | Phase::Open { .. }) => {
            if end == End::AnotherComputer {
                // It may have made a new certificate since it said this one.
                ask(state, effects);
            }
            asks_again(state, Trouble::Ended(end))
        }
        _ => Changed::No,
    }
}

fn put_in(state: &mut State, input: ScreenInput, effects: &mut Vec<Effect>) -> Changed {
    if !matches!(state.phase, Phase::Open { .. }) {
        return Changed::No;
    }
    let pressed = match input {
        ScreenInput::Key { key, press } => Some((Down::Key(key), press)),
        ScreenInput::Button { button, press } => Some((Down::Button(button), press)),
        ScreenInput::Point { .. } | ScreenInput::Wheel { .. } => None,
    };
    if let Some((it, press)) = pressed {
        let at = state.down.iter().position(|down| *down == it);
        match (press, at) {
            (Press::Down, None) => state.down.push(it),
            // A key held down says so again and again.
            (Press::Down, Some(_)) => {}
            (Press::Up, Some(at)) => {
                state.down.remove(at);
            }
            // It went down before the keyboard typed there.
            (Press::Up, None) => return Changed::No,
        }
    }
    if GIVE_BACK
        .iter()
        .all(|key| state.down.contains(&Down::Key(*key)))
    {
        tracing::info!(name = %state.computer.name, "the keyboard is this computer's again");
        // The last of them was never put in there.
        state.down.pop();
        return typing(state, false, effects);
    }
    if let ScreenInput::Key {
        key: KeyCode::LEFT_META | KeyCode::RIGHT_META,
        press: Press::Up,
    } = input
    {
        // macOS does not say that a key came up while Command was down.
        let is_modifier = |down: &Down| matches!(down, Down::Key(key) if key.is_modifier());
        let (kept, unheard) = state
            .down
            .drain(..)
            .partition(|down| is_modifier(down) || matches!(down, Down::Button(_)));
        state.down = unheard;
        lift(state, effects);
        state.down = kept;
    }
    effects.push(Effect::PutIn(input));
    Changed::No
}

/// The keyboard came to the screen or left it. What is down there is lifted when it leaves, since nobody hears it here
/// any more when the user lifts it.
fn typing(state: &mut State, typing: bool, effects: &mut Vec<Effect>) -> Changed {
    if !typing {
        lift(state, effects);
    }
    if std::mem::replace(&mut state.typing, typing) == typing {
        Changed::No
    } else {
        Changed::Yes
    }
}

/// Lifts everything that is down there, the last first.
fn lift(state: &mut State, effects: &mut Vec<Effect>) {
    let lifted = state.down.drain(..).rev().map(|down| match down {
        Down::Key(key) => ScreenInput::Key {
            key,
            press: Press::Up,
        },
        Down::Button(button) => ScreenInput::Button {
            button,
            press: Press::Up,
        },
    });
    effects.extend(lifted.map(Effect::PutIn));
}

fn ctrl_alt_del(state: &mut State, effects: &mut Vec<Effect>) {
    if !matches!(state.phase, Phase::Open { .. }) {
        return;
    }
    lift(state, effects);
    let keys = [KeyCode::LEFT_CONTROL, KeyCode::LEFT_ALT, KeyCode::DELETE];
    let down = keys.map(|key| (key, Press::Down));
    let up = keys.map(|key| (key, Press::Up));
    let presses = down.into_iter().chain(up.into_iter().rev());
    effects.extend(presses.map(|(key, press)| Effect::PutIn(ScreenInput::Key { key, press })));
}
