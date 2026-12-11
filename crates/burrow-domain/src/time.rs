use std::time::Duration;

/// A moment on the monotonic clock, as the time since that clock started. The core is given it; it never reads a
/// clock itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Timestamp(Duration);

impl Timestamp {
    pub const fn from_start(since_start: Duration) -> Self {
        Self(since_start)
    }

    /// How long after `earlier` this is; zero when it is not later.
    pub fn since(self, earlier: Self) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
}

impl std::ops::Add<Duration> for Timestamp {
    type Output = Self;

    /// The moment `later` after this one.
    fn add(self, later: Duration) -> Self {
        Self(self.0.saturating_add(later))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_since_an_earlier_moment_never_goes_negative() {
        let one = Timestamp::from_start(Duration::from_secs(1));
        let three = Timestamp::from_start(Duration::from_secs(3));
        assert_eq!(three.since(one), Duration::from_secs(2));
        assert_eq!(one.since(three), Duration::ZERO);
    }

    #[test]
    fn a_moment_later_is_that_much_after() {
        let one = Timestamp::from_start(Duration::from_secs(1));
        let later = one + Duration::from_millis(400);
        assert_eq!(later.since(one), Duration::from_millis(400));
    }
}
