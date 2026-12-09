//! The system clock: the one place the bin reads time.

use std::time::Instant;

use burrow_app::port::clock::Clock;
use burrow_domain::Timestamp;

/// Time since this clock was started, on the monotonic clock.
pub(crate) struct SystemClock {
    started: Instant,
}

impl SystemClock {
    pub(crate) fn start() -> Self {
        Self {
            started: Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_start(self.started.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_clock_never_goes_back() {
        let clock = SystemClock::start();

        let first = clock.now();
        let second = clock.now();

        assert!(second >= first);
    }
}
