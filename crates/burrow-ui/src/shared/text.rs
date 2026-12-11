//! How a value reads as text, where more than one View sets it the same way. The line language's own text (`micro`,
//! letter spacing, the dash for an unknown value) is in `saseon::text`.

use std::time::Duration;

/// A round trip in whole milliseconds, to the nearest and never less than 1, so a connection that stands is never read
/// as "0 ms". Past what a `u32` holds it is the most that holds.
pub(crate) fn whole_milliseconds(round_trip: Duration) -> u32 {
    let nearest = (round_trip.as_micros() + 500) / 1000;
    u32::try_from(nearest.max(1)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::whole_milliseconds;

    #[test]
    fn whole_milliseconds_rounds_to_the_nearest_and_never_reads_zero() {
        for (round_trip, expected) in [
            (Duration::from_micros(300), 1),
            (Duration::from_micros(2400), 2),
            (Duration::from_micros(2500), 3),
            (Duration::from_millis(1200), 1200),
            (Duration::ZERO, 1),
            (Duration::MAX, u32::MAX),
        ] {
            assert_eq!(whole_milliseconds(round_trip), expected, "{round_trip:?}");
        }
    }
}
