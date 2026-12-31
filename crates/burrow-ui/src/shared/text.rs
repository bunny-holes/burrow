//! How a value and a heading read, where more than one View says them the same way. How they look is saseon's: a line
//! names its step (`saseon::text::Step`), and the dash for an unknown value is `saseon::text::NO_VALUE`.

use std::time::Duration;

use saseon::text::Step;
use saseon::{
    Div, ElementId, InteractiveElement as _, ParentElement as _, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, ThemeStyled as _, div,
};

/// The four left modifiers, as the keyboard here names them.
pub(crate) const GIVE_BACK: [&str; 4] = if cfg!(target_os = "macos") {
    ["Control", "Shift", "Option", "Command"]
} else {
    ["Ctrl", "Shift", "Alt", "Windows"]
};

/// A heading, which a screen reader finds by its `level`, set in `step`. A test finds it by its id.
pub(crate) fn heading(
    id: &'static str,
    level: usize,
    words: impl Into<SharedString>,
    step: Step,
) -> Stateful<Div> {
    let words = words.into();
    div()
        .id(ElementId::from(id))
        .debug_selector(move || id.to_owned())
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(words.clone())
        .step(step)
        .child(words)
}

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
