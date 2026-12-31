use std::time::Duration;

use crate::Timestamp;

// Several probes fit in the receiver's 400 ms held-key timeout.
const PROBE: Duration = Duration::from_millis(100);
const SILENCE: Duration = Duration::from_millis(600);
const NO_INPUT: Duration = Duration::from_secs(1);

/// The computer in control waits for two separate facts: the other end still answers,
/// and its OS still sees input when we send it. An idle hand needs only replies.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReturnHome {
    sent: u64,
    /// How many were sent before the crossing.
    sent_before: u64,
    answered: u64,
    probe_at: Timestamp,
    answer_by: Timestamp,
    pending: Option<PendingInput>,
}

/// A progress report covers input sent before its probe. Input can keep arriving
/// while that probe is on its way back.
#[derive(Clone, Copy, Debug)]
struct PendingInput {
    first_after: u64,
    last_after: u64,
    by: Timestamp,
}

impl ReturnHome {
    pub fn crossed(&mut self, now: Timestamp) {
        // Numbers keep increasing across crossings, even to the same computer.
        self.sent_before = self.sent;
        self.answered = self.sent;
        self.probe_at = now + PROBE;
        self.answer_by = now + SILENCE;
        self.pending = None;
        self.sent_input(now);
    }

    /// More input cannot extend the deadline. Only progress on the other computer can.
    pub fn sent_input(&mut self, now: Timestamp) {
        if let Some(pending) = &mut self.pending {
            pending.last_after = self.sent;
        } else {
            self.pending = Some(PendingInput {
                first_after: self.sent,
                last_after: self.sent,
                by: now + NO_INPUT,
            });
        }
    }

    pub fn wake_at(&self) -> Timestamp {
        self.probe_at
            .min(self.answer_by)
            .min(self.pending.map_or(self.probe_at, |input| input.by))
    }

    pub fn silent(&self, now: Timestamp) -> bool {
        now >= self.answer_by
    }

    pub fn expired(&self, now: Timestamp) -> bool {
        self.silent(now) || self.pending.is_some_and(|input| now >= input.by)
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
        if put_in
            && let Some(input) = &mut self.pending
            && probe > input.first_after
        {
            if probe > input.last_after {
                self.pending = None;
            } else {
                input.first_after = probe;
                input.by = now + NO_INPUT;
            }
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
    fn an_answer_already_on_its_way_cannot_confirm_a_later_key() {
        let mut home = ReturnHome::default();
        home.crossed(at(0));
        home.probe(at(100));
        home.sent_input(at(101));
        home.answered(at(110), 1, true);
        for ms in (200..=1100).step_by(100) {
            let probe = home.probe(at(ms)).expect("probe due");
            home.answered(at(ms), probe, false);
        }
        assert_eq!(home.wake_at(), at(1110));
        assert!(home.expired(at(1110)));
    }

    #[test]
    fn progress_keeps_a_busy_mouse_away_then_the_hand_can_rest() {
        let mut home = ReturnHome::default();
        home.crossed(at(0));
        for ms in (100..=5000).step_by(100) {
            let probe = home.probe(at(ms)).expect("probe due");
            if ms < 3000 {
                home.sent_input(at(ms + 1));
            }
            home.answered(at(ms + 2), probe, ms <= 3000);
            assert!(!home.expired(at(ms + 2)));
        }
        home.probe(at(5100));
        home.sent_input(at(5110));
        home.answered(at(5120), 51, true);
        for ms in (5200..=6100).step_by(100) {
            let probe = home.probe(at(ms)).expect("probe due");
            home.answered(at(ms), probe, false);
        }
        assert!(!home.expired(at(6109)));
        assert!(home.expired(at(6110)));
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
