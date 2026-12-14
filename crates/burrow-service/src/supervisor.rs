//! What the service decides: in which session Burrow's core runs, when it starts again, and when it is stopped or ended.
//! Plain values in, one action out; the Windows end does it. Time is an argument.

use std::time::{Duration, Instant};

/// How long a core has to stop once told, before its process is ended.
pub const STOP_PATIENCE: Duration = Duration::from_secs(5);

/// A core that ran this long had no trouble starting: when it ends, the count of quick ends starts over.
pub const STEADY: Duration = Duration::from_secs(60);

/// The longest wait before a core that keeps ending is started again.
pub const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// How often to look for the computer's screen while no session is on it, between the notices that it moved.
pub const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// A Windows session, by its number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SessionId(u32);

impl SessionId {
    pub const fn new(number: u32) -> Self {
        Self(number)
    }

    /// The session on the computer's screen, from what Windows says of it: none while Windows moves the screen from one
    /// session to another, which it says as `0xFFFFFFFF`. Session 0 holds the services and is never on the screen, so
    /// nothing is started there either.
    pub const fn on_screen(said: u32) -> Option<Self> {
        match said {
            0 | u32::MAX => None,
            number => Some(Self(number)),
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

/// What happened to the service.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// The service began.
    Started,
    /// A session connected or disconnected, on the screen or remotely, signed in or out, locked or unlocked: the screen
    /// may show another session now.
    SessionChanged,
    /// The core's process ended, told to or not.
    CoreEnded,
    /// The moment `Supervisor::wake_at` asked for came.
    Woke,
    /// The system asks the service to stop: it is stopped, or the computer shuts down.
    StopAsked,
}

/// What the service does next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Start the core in this session.
    Start(SessionId),
    /// Tell the core to stop, which it does once it let go of what it put in.
    Stop,
    /// The core did not stop in time: end its process.
    End,
    /// The service is done: say it stopped.
    Done,
}

/// Keeps one core on the computer's screen.
#[derive(Debug, Default)]
pub struct Supervisor {
    core: Core,
    /// How many times in a row the core ended soon after it started.
    quick_ends: u32,
    /// The service is stopping: no core starts again.
    stopping: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Core {
    /// No core runs. `look_at` is when to try again: after a core ended too soon, or while no session is on the screen.
    #[default]
    Idle,
    Waiting {
        look_at: Instant,
    },
    Running {
        session: SessionId,
        since: Instant,
    },
    /// Told to stop; ended at `give_up` unless it stopped by then.
    Stopping {
        give_up: Instant,
        ended: bool,
    },
}

impl Supervisor {
    /// What to do about `event` at `now`, when the session on the computer's screen is `screen` (none while Windows moves
    /// it from one session to another).
    pub fn handle(
        &mut self,
        event: Event,
        now: Instant,
        screen: Option<SessionId>,
    ) -> Option<Action> {
        match (event, self.core) {
            (Event::StopAsked, Core::Running { .. }) => {
                self.stopping = true;
                Some(self.stop(now))
            }
            (Event::StopAsked, Core::Stopping { .. }) => {
                self.stopping = true;
                None
            }
            (Event::StopAsked, Core::Idle | Core::Waiting { .. }) => {
                self.stopping = true;
                Some(Action::Done)
            }
            (_, _) if self.stopping => match (event, self.core) {
                (Event::CoreEnded, Core::Stopping { .. }) => {
                    self.core = Core::Idle;
                    Some(Action::Done)
                }
                (Event::Woke, Core::Stopping { give_up, ended }) => {
                    self.end_if_late(now, give_up, ended)
                }
                _ => None,
            },
            (Event::SessionChanged, Core::Running { session, .. }) => {
                // Locking, unlocking and signing in keep the session: the core follows the desktop itself.
                (screen != Some(session)).then(|| self.stop(now))
            }
            (Event::Started, _) | (Event::SessionChanged, Core::Idle | Core::Waiting { .. }) => {
                self.start(now, screen)
            }
            (Event::CoreEnded, Core::Stopping { .. }) => {
                // It was told to stop because the screen moved: no fault of its own.
                self.start(now, screen)
            }
            (Event::CoreEnded, Core::Running { since, .. }) => {
                self.ended_by_itself(now, since);
                None
            }
            (Event::Woke, Core::Waiting { look_at }) if now >= look_at => self.start(now, screen),
            (Event::Woke, Core::Stopping { give_up, ended }) => {
                self.end_if_late(now, give_up, ended)
            }
            _ => None,
        }
    }

    /// When the service must be woken with `Event::Woke` if nothing happens before.
    pub fn wake_at(&self) -> Option<Instant> {
        match self.core {
            Core::Waiting { look_at } => Some(look_at),
            Core::Stopping {
                give_up,
                ended: false,
            } => Some(give_up),
            Core::Idle | Core::Running { .. } | Core::Stopping { ended: true, .. } => None,
        }
    }

    fn start(&mut self, now: Instant, screen: Option<SessionId>) -> Option<Action> {
        let Some(session) = screen else {
            self.core = Core::Waiting {
                look_at: now + LOOK_AGAIN,
            };
            return None;
        };
        self.core = Core::Running {
            session,
            since: now,
        };
        Some(Action::Start(session))
    }

    fn stop(&mut self, now: Instant) -> Action {
        self.core = Core::Stopping {
            give_up: now + STOP_PATIENCE,
            ended: false,
        };
        Action::Stop
    }

    fn end_if_late(&mut self, now: Instant, give_up: Instant, ended: bool) -> Option<Action> {
        if ended || now < give_up {
            return None;
        }
        self.core = Core::Stopping {
            give_up,
            ended: true,
        };
        Some(Action::End)
    }

    /// The core ended without being told, or could not start: it starts again after a wait that doubles with each
    /// quick end, up to `LONGEST_WAIT`.
    fn ended_by_itself(&mut self, now: Instant, since: Instant) {
        self.quick_ends = if now.duration_since(since) >= STEADY {
            1
        } else {
            self.quick_ends.saturating_add(1)
        };
        self.core = Core::Waiting {
            look_at: now + wait_after(self.quick_ends),
        };
    }
}

/// The wait before starting a core again after `quick_ends` quick ends in a row: a second, then twice as long each
/// time, up to `LONGEST_WAIT`.
pub fn wait_after(quick_ends: u32) -> Duration {
    let doublings = quick_ends.saturating_sub(1).min(16);
    Duration::from_secs(1u64 << doublings).min(LONGEST_WAIT)
}
