use std::time::Duration;

use crate::Timestamp;

// Several probes fit in the receiver's 400 ms held-key timeout.
const PROBE: Duration = Duration::from_millis(100);
const SILENCE: Duration = Duration::from_millis(600);
const NO_INPUT: Duration = Duration::from_secs(1);

/// The computer in control waits for two separate facts: the other end still answers,
/// and its OS has seen input since the crossing. An idle hand after that is fine.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReturnHome {
    sent: u64,
    /// How many were sent before the crossing.
    sent_before: u64,
    answered: u64,
    probe_at: Timestamp,
    answer_by: Timestamp,
    input_by: Option<Timestamp>,
}

impl ReturnHome {
    pub fn crossed(&mut self, now: Timestamp) {
        // Numbers keep increasing across crossings, even to the same computer.
        self.sent_before = self.sent;
        self.answered = self.sent;
        self.probe_at = now + PROBE;
        self.answer_by = now + SILENCE;
        self.input_by = Some(now + NO_INPUT);
    }

    pub fn wake_at(&self) -> Timestamp {
        self.probe_at
            .min(self.answer_by)
            .min(self.input_by.unwrap_or(self.probe_at))
    }

    pub fn expired(&self, now: Timestamp) -> bool {
        now >= self.answer_by || self.input_by.is_some_and(|at| now >= at)
    }

    /// Whether the other end answered since the crossing, so it knows of it.
    pub fn was_answered(&self) -> bool {
        self.answered > self.sent_before
    }

    pub fn probe(&mut self, now: Timestamp) -> Option<u64> {
        if now < self.probe_at {
            return None;
        }
        self.probe_at = now + PROBE;
        self.sent += 1;
        Some(self.sent)
    }

    pub fn answered(&mut self, now: Timestamp, probe: u64, put_in: bool) {
        if probe <= self.answered || probe > self.sent || self.expired(now) {
            return;
        }
        self.answered = probe;
        self.answer_by = now + SILENCE;
        if put_in {
            self.input_by = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_start(Duration::from_millis(ms))
    }

    #[test]
    fn replies_without_input_do_not_keep_the_pointer_away() {
        let mut home = ReturnHome::default();
        home.crossed(at(0));
        for ms in (100..1000).step_by(100) {
            let probe = home.probe(at(ms)).expect("time for another probe");
            home.answered(at(ms), probe, false);
            assert!(!home.expired(at(ms)));
        }
        assert!(home.expired(at(1000)));
    }

    #[test]
    fn an_idle_hand_is_fine_but_old_or_late_answers_do_not_count() {
        let mut home = ReturnHome::default();
        home.crossed(at(0));
        home.probe(at(100));
        home.answered(at(100), 1, true);
        home.probe(at(500));
        home.answered(at(500), 2, false);
        assert!(!home.expired(at(1000)));
        home.crossed(at(1000));
        home.answered(at(1200), 2, true);
        home.probe(at(1300));
        home.answered(at(1600), 3, true);
        assert!(home.expired(at(1600)));
    }
}
