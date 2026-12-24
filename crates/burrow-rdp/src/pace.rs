//! How fast a screen was, for the log: what somebody means by slow can be read there afterwards. Numbers alone, nothing of
//! what the screen showed or what was typed.

use std::time::Duration;

use tokio::time::Instant;

/// The most milliseconds between two pictures for each count but the last: at 60 a second, at 30, slower than either.
const APART: [u128; 4] = [20, 40, 70, 150];

#[derive(Default)]
pub(crate) struct Pace {
    pictures: u32,
    /// How many came within each of [`APART`] of the one before, and how many later.
    apart: [u32; APART.len() + 1],
    decoding: Took,
    copying: Took,
    /// From a key or a button to the next picture, which is most often what it did.
    answering: Took,
    asked_at: Option<Instant>,
}

/// How long something took, all together and at most.
#[derive(Default)]
struct Took {
    times: u32,
    all: Duration,
    longest: Duration,
}

impl Took {
    fn add(&mut self, took: Duration) {
        self.times += 1;
        self.all += took;
        self.longest = self.longest.max(took);
    }

    fn mean(&self) -> Duration {
        self.all.checked_div(self.times).unwrap_or_default()
    }
}

impl Pace {
    /// The user pressed something, and waits for what it does.
    pub(crate) fn asked(&mut self, now: Instant) {
        self.asked_at.get_or_insert(now);
    }

    pub(crate) fn decoded(&mut self, took: Duration) {
        self.decoding.add(took);
    }

    /// A picture is shown `now`, after the one `before`. Copying it out took `copying`.
    pub(crate) fn shown(&mut self, before: Instant, now: Instant, copying: Duration) {
        self.pictures += 1;
        let apart = (now - before).as_millis();
        self.apart[APART.iter().filter(|&&most| apart > most).count()] += 1;
        self.copying.add(copying);
        if let Some(asked_at) = self.asked_at.take() {
            self.answering.add(now - asked_at);
        }
    }
}

impl Drop for Pace {
    fn drop(&mut self) {
        if self.pictures == 0 {
            return;
        }
        tracing::info!(
            pictures = self.pictures,
            apart = ?self.apart,
            decoding = ?self.decoding.all,
            longest = ?self.decoding.longest,
            copying = ?self.copying.all,
            answers = self.answering.times,
            answer = ?self.answering.mean(),
            slowest = ?self.answering.longest,
            "how fast the screen was"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_counted_by_how_far_apart_they_came() {
        let start = Instant::now();
        let mut pace = Pace::default();
        let mut before = start;
        for apart in [16, 17, 33, 41, 200] {
            let now = before + Duration::from_millis(apart);
            pace.shown(before, now, Duration::ZERO);
            before = now;
        }
        assert_eq!(pace.pictures, 5);
        assert_eq!(pace.apart, [2, 1, 1, 0, 1]);
    }

    #[test]
    fn an_answer_is_timed_from_the_first_press_to_the_next_picture() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let mut pace = Pace::default();
        pace.asked(at(10));
        pace.asked(at(30));
        pace.shown(start, at(50), Duration::ZERO);
        // Nobody waited for this one.
        pace.shown(at(50), at(500), Duration::ZERO);
        pace.asked(at(510));
        pace.shown(at(500), at(530), Duration::ZERO);

        assert_eq!(pace.answering.times, 2);
        assert_eq!(pace.answering.mean(), Duration::from_millis(30));
        assert_eq!(pace.answering.longest, Duration::from_millis(40));
    }
}
