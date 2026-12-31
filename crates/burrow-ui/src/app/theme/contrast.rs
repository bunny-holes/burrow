//! Contrast in both looks for the colour pairs Burrow uses, including text inherited from a fill.
//! saseon checks its own components. The logo and purely decorative lines are exempt (WCAG 2.2, 1.4.3 and 1.4.11).

use std::collections::BTreeSet;

use saseon::test::{self, Need, Pair};
use saseon::theme::{Fill, Theme, ThemeMode, Tone};

use super::SCHEME;

const LOOKS: [(ThemeMode, &str); 2] = [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")];

/// What is written or drawn, its tone, the fill under it, and whether it is read or only seen.
const DRAWN: [(&str, Tone, Fill, Need); 9] = [
    (
        "ink on panel: headings, names, what the desk tells, the log's lines",
        Tone::Ink,
        Fill::Panel,
        Need::Text,
    ),
    (
        "ink on panel2: the title bar's name under the pointer",
        Tone::Ink,
        Fill::Panel2,
        Need::Text,
    ),
    (
        "muted on panel: details, a stopped toolbar's facts, a log line's time",
        Tone::Muted,
        Fill::Panel,
        Need::Text,
    ),
    (
        "muted on panel2: how a computer is reached, on its strip under the pointer",
        Tone::Muted,
        Fill::Panel2,
        Need::Text,
    ),
    (
        "signal on panel2: not reachable, on the strip under the pointer",
        Tone::Signal,
        Fill::Panel2,
        Need::Text,
    ),
    (
        "error on panel: a wrong code, why nobody was signed in",
        Tone::Error,
        Fill::Panel,
        Need::Text,
    ),
    (
        "warning on panel: the log's warnings",
        Tone::Warning,
        Fill::Panel,
        Need::Text,
    ),
    (
        "accent on panel: a new computer's ring, the graph of round trips",
        Tone::Accent,
        Fill::Panel,
        Need::Graphic,
    ),
    (
        "onaccent on accent: the mark of who is in control, on this computer's card",
        Tone::OnAccent,
        Fill::Accent,
        Need::Graphic,
    ),
];

fn pairs_drawn(theme: &Theme) -> Vec<Pair> {
    let (panel, text) = theme.fill(Fill::Panel);
    DRAWN
        .into_iter()
        .map(|(what, tone, fill, need)| Pair::new(what, theme.tone(tone), theme.fill(fill).0, need))
        .chain([Pair::new(
            "panel: return keys and instructions",
            text,
            panel,
            Need::Text,
        )])
        .collect()
}

/// The pairs under what they need today, by look, with why and where they are to be fixed. A pair that falls under its
/// need fails the test, and so does one of these once it passes. None is: #27 fixed the last five.
const UNDER: [(ThemeMode, &str, &str); 0] = [];

fn look_named(look: ThemeMode) -> &'static str {
    LOOKS
        .into_iter()
        .find(|(each, _)| *each == look)
        .map_or("?", |(_, name)| name)
}

#[test]
fn every_pair_burrow_draws_has_the_contrast_it_needs_or_is_known_not_to() {
    let mut table = String::new();
    let mut under = BTreeSet::new();
    for (look, look_name) in LOOKS {
        let pairs = pairs_drawn(&Theme::new(SCHEME, look));
        table.push_str(SCHEME.name());
        table.push(' ');
        table.push_str(look_name);
        table.push('\n');
        table.push_str(&test::contrast_table(&pairs));
        under.extend(
            pairs
                .iter()
                .filter(|pair| !pair.passes())
                .map(|pair| (look_name, pair.what())),
        );
    }
    // The table first, so a change to it shows even when the list is wrong too.
    insta::assert_snapshot!("contrast", table);
    let known: BTreeSet<(&str, &str)> = UNDER
        .into_iter()
        .map(|(look, what, _)| (look_named(look), what))
        .collect();
    assert_eq!(under, known, "the pairs under what they need");
}
