//! A sleeping Mac can have no active display. Give Quartz the entry before any
//! following input once it has a display again. The core must stay free to answer
//! probes, cancel this crossing or give the keyboard back in the meantime.

use std::time::{Duration, Instant};

use burrow_app::port::input_capture::Screen;
use burrow_domain::{Along, Edge, Input};

use crate::screen::{self, Activity};

/// Check before the sender's one-second input deadline. If the screen never
/// appears, never replay the crossing when somebody wakes the Mac much later.
const MAX_WAIT: Duration = Duration::from_millis(900);
const MAX_INPUTS: usize = 1024;

#[derive(Default)]
pub(crate) struct Display {
    activity: Activity,
    next_activity: Option<Instant>,
    pending: Pending,
}

#[derive(Default)]
enum Pending {
    #[default]
    None,
    Waking(Crossing),
    Cancelled,
}

pub(crate) struct Crossing {
    pub(crate) edge: Edge,
    pub(crate) along: Along,
    pub(crate) inputs: Vec<Input>,
    until: Instant,
}

impl Display {
    /// Only called on a trusted crossing, never on discovery, pairing or a probe.
    pub(crate) fn enter(&mut self, edge: Edge, along: Along) -> bool {
        let screen = screen::current();
        if screen == Screen::Unknown {
            return false;
        }
        let now = Instant::now();
        if !self.declare(now) && screen == Screen::Asleep {
            return false;
        }
        self.pending = if screen == Screen::Asleep {
            tracing::info!("waking the display for the shared pointer");
            Pending::Waking(Crossing {
                edge,
                along,
                inputs: Vec::with_capacity(MAX_INPUTS),
                until: now + MAX_WAIT,
            })
        } else {
            Pending::None
        };
        true
    }

    pub(crate) fn waiting(&self) -> bool {
        !matches!(self.pending, Pending::None)
    }

    fn declare(&mut self, now: Instant) -> bool {
        self.next_activity = Some(now + Duration::from_secs(5));
        self.activity.declare()
    }

    pub(crate) fn defer(&mut self, input: Input) -> bool {
        let now = Instant::now();
        match &mut self.pending {
            Pending::None => {
                if self.next_activity.is_some_and(|next| now >= next) {
                    self.declare(now);
                }
                false
            }
            Pending::Waking(crossing)
                if now < crossing.until && crossing.inputs.len() < MAX_INPUTS =>
            {
                crossing.inputs.push(input);
                true
            }
            Pending::Waking(_) | Pending::Cancelled => {
                self.pending = Pending::Cancelled;
                true
            }
        }
    }

    /// A progress probe arrives every 100 ms, even when the user stops moving.
    pub(crate) fn ready(&mut self) -> Option<Crossing> {
        if !matches!(self.pending, Pending::Waking(_)) {
            return None;
        }
        self.resume(screen::current(), Instant::now())
    }

    fn resume(&mut self, screen: Screen, now: Instant) -> Option<Crossing> {
        match std::mem::take(&mut self.pending) {
            Pending::Waking(crossing) if now >= crossing.until || screen == Screen::Unknown => {
                self.pending = Pending::Cancelled;
            }
            Pending::Waking(crossing) if screen != Screen::Asleep => return Some(crossing),
            pending => self.pending = pending,
        }
        None
    }

    pub(crate) fn cancel(&mut self) {
        self.pending = Pending::None;
        self.next_activity = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use burrow_domain::{KeyCode, Press};

    fn waking(now: Instant) -> Display {
        Display {
            pending: Pending::Waking(Crossing {
                edge: Edge::Bottom,
                along: Along::START,
                inputs: Vec::new(),
                until: now + MAX_WAIT,
            }),
            ..Display::default()
        }
    }

    #[test]
    fn the_lock_screen_gets_the_entry_and_following_input_in_order_once() {
        let now = Instant::now();
        let mut display = waking(now);
        let inputs = [
            Input::Motion { dx: 0., dy: -2. },
            Input::Key {
                key: KeyCode::LEFT_SHIFT,
                press: Press::Down,
            },
            Input::Key {
                key: KeyCode::LEFT_SHIFT,
                press: Press::Up,
            },
        ];
        for input in inputs {
            assert!(display.defer(input));
        }
        assert!(display.resume(Screen::Asleep, now).is_none());
        let crossing = display
            .resume(Screen::Locked, now)
            .expect("the display woke");
        assert_eq!(
            (crossing.edge, crossing.along),
            (Edge::Bottom, Along::START)
        );
        assert_eq!(crossing.inputs, inputs);
        assert!(display.resume(Screen::Ready, now).is_none());
    }

    #[test]
    fn overflowing_the_wait_drops_the_whole_crossing_including_any_held_keys() {
        let now = Instant::now();
        let mut display = waking(now);
        let motion = Input::Motion { dx: 1., dy: 2. };
        assert!(display.defer(Input::Key {
            key: KeyCode::LEFT_SHIFT,
            press: Press::Down
        }));
        for _ in 0..MAX_INPUTS {
            assert!(display.defer(motion));
        }
        assert!(display.resume(Screen::Locked, now).is_none());
        assert!(display.defer(motion));
        display.cancel();
        assert!(!display.waiting());
    }

    #[test]
    fn a_cancelled_or_expired_crossing_cannot_replay_input() {
        let now = Instant::now();
        let mut display = waking(now);
        display.cancel();
        assert!(display.resume(Screen::Locked, now).is_none());
        for (screen, at) in [(Screen::Unknown, now), (Screen::Ready, now + MAX_WAIT)] {
            let mut display = waking(now);
            assert!(display.resume(screen, at).is_none());
            assert!(display.resume(Screen::Ready, at).is_none());
            assert!(display.waiting());
        }
    }
}
