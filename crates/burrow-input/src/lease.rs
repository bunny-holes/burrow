//! How long a capture may last without the core: the watchdog that lets go of the pointer and keyboard when the core
//! stops keeping them, as when its thread hangs. The release keys work without the core too (`release_keys.rs`); this
//! needs no hand at all.

use std::time::{Duration, Instant};

use burrow_app::port::input_capture::KEEP_FOR;

/// Whether a capture is on, and until when it holds without being kept again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lease {
    until: Option<Instant>,
}

impl Lease {
    /// The pointer crossed and is captured: it holds for `KEEP_FOR` before the core first keeps it.
    pub(crate) fn crossed(&mut self, now: Instant) {
        self.until = Some(now + KEEP_FOR);
    }

    /// The core kept the capture: it holds for `KEEP_FOR` from now. Keeping a capture that is not on starts none.
    pub(crate) fn kept(&mut self, now: Instant) {
        if self.until.is_some() {
            self.until = Some(now + KEEP_FOR);
        }
    }

    /// The capture ended, whatever ended it.
    pub(crate) fn ended(&mut self) {
        self.until = None;
    }

    /// When the capture is to be let go, if it is on.
    #[cfg(test)]
    pub(crate) fn until(self) -> Option<Instant> {
        self.until
    }

    /// Whether the capture is on and was not kept in time. It ends: told once.
    pub(crate) fn run_out(&mut self, now: Instant) -> bool {
        let out = self.until.is_some_and(|until| now >= until);
        if out {
            self.until = None;
        }
        out
    }

    /// How long to wait for the next event before looking again: at most `longest`, and no later than the lease ends.
    pub(crate) fn wait(self, now: Instant, longest: Duration) -> Duration {
        self.until.map_or(longest, |until| {
            until.saturating_duration_since(now).min(longest)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Duration = Duration::from_millis(250);

    #[test]
    fn a_capture_the_core_keeps_holds_for_as_long_as_it_is_kept() {
        let start = Instant::now();
        let mut lease = Lease::default();
        lease.crossed(start);
        // The core keeps it with each probe, every 100 ms, for a minute.
        for tenth in 1..=600 {
            let now = start + Duration::from_millis(100 * tenth);
            assert!(!lease.run_out(now), "kept at {tenth}");
            lease.kept(now);
        }
    }

    #[test]
    fn a_capture_the_core_stops_keeping_is_let_go_a_second_later_once() {
        let start = Instant::now();
        let mut lease = Lease::default();
        lease.crossed(start);
        lease.kept(start + Duration::from_millis(300));
        assert!(!lease.run_out(start + Duration::from_millis(1299)));
        assert!(lease.run_out(start + Duration::from_millis(1300)));
        assert!(
            !lease.run_out(start + Duration::from_millis(1400)),
            "told once"
        );
        assert_eq!(lease.until(), None);
    }

    #[test]
    fn a_core_that_never_keeps_the_capture_loses_it_a_second_after_the_crossing() {
        let start = Instant::now();
        let mut lease = Lease::default();
        lease.crossed(start);
        assert!(lease.run_out(start + KEEP_FOR));
    }

    #[test]
    fn keeping_after_the_end_starts_nothing() {
        let start = Instant::now();
        let mut lease = Lease::default();
        lease.kept(start);
        assert_eq!(lease.until(), None, "nothing captured yet");
        lease.crossed(start);
        lease.ended();
        lease.kept(start + Duration::from_millis(100));
        assert_eq!(
            lease.until(),
            None,
            "a keeping late for a capture that ended"
        );
        assert!(!lease.run_out(start + Duration::from_secs(5)));
    }

    #[test]
    fn the_thread_waits_no_later_than_the_lease_ends() {
        let start = Instant::now();
        let mut lease = Lease::default();
        assert_eq!(lease.wait(start, LOOK), LOOK, "nothing captured");
        lease.crossed(start);
        assert_eq!(lease.wait(start, LOOK), LOOK);
        let late = start + Duration::from_millis(900);
        assert_eq!(lease.wait(late, LOOK), Duration::from_millis(100));
        assert_eq!(
            lease.wait(start + Duration::from_secs(2), LOOK),
            Duration::ZERO
        );
    }
}
