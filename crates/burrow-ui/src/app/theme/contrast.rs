//! The contrast of every pair of colours Burrow's own views pick on saseon's theme tokens, in light and dark, kept as a
//! table (`saseon::test::contrast_table`). saseon checks the pairs its controls draw; these are the ones Burrow chooses
//! itself. A disabled control, the logo and the lines that only divide (a panel's border, the board's grid, the corner
//! marks) need no contrast (WCAG 2.2, 1.4.3 and 1.4.11), so they are not here.

use std::collections::BTreeSet;

use saseon::Hsla;
use saseon::test::{self, Need, Pair};
use saseon::theme::{Theme, ThemeMode};

use super::SCHEME;
use crate::shared::theme::{accent_on_panel2, accent_text};

const LOOKS: [(ThemeMode, &str); 2] = [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")];

const INK_TEXT: &str = "ink on panel: names, titles, values, the log's lines, a typed code";
const INK_HEAD: &str = "ink on panel2: the debug window's head, the desk window's title on hover";
const MUTED_TEXT: &str = "muted on panel: details, micro lines, a log line's time, a name offline, placed or ignored, a code to type";
const MUTED_ON_PANEL2: &str = "muted on panel2: a number field's unit, a join's latency";
const ACCENT_TEXT: &str =
    "accent text on panel, 700 in light: the log's count of warnings, why there is no screen";
const ACCENT_ON_HEAD: &str = "accent text on panel2: not reachable, on the strip under the pointer";
const ONACCENT_TEXT: &str =
    "onaccent on accent: this computer's card, the Place button pressed, a notice's icon";
const ONPLATE_TEXT: &str = "onplate on plate: a notice's name, the chosen port";
const ONPLATE_LINE: &str = "onplate at 70% on plate: a notice's line";
const OVER_NAME: &str =
    "ink on accent at 20% over panel2: the name in the cell a computer is dragged over";
const INK_MARK: &str = "ink on panel: a button's line, the debug window's live ring, a waiting card's dashes, the caret";
const FAINT_INK: &str = "ink at 75% on panel: the debug window's offline ring";
const FAINT_ONACCENT: &str = "onaccent at 75% on accent: a notice's disconnected ring";
const MUTED_MARK: &str =
    "muted on panel: a closed tab's icon, an OS icon, a quiet button, the placed ring";
const ACCENT_MARK: &str = "accent on panel: a new computer's line and ring, a shelf card's brackets, the tab dot, a warn mark, the sparkline";
const ACCENT_ON_PANEL2: &str = "accent on panel2, 600 in light: tab bar and focus ring, free cell, live join, card ring and brackets";
const INK_ON_PANEL2: &str = "ink on panel2: the open tab's icon";
const HAIR_MARK: &str = "hair on panel: an ignored computer's line and icon, the log's info mark";
const IGNORED_RING: &str = "muted at 75% on panel: an ignored computer's ring";
const DOWN_JOIN: &str = "muted at 75% on panel2: a join that is down";
const TAKEN_HATCH: &str = "muted at 80% on panel2: a taken cell's hatching";
const DISAGREE_MARK: &str =
    "muted at 80% on panel: the mark on a card whose desks disagree, connected or waiting";
const DISAGREE_MARK_OFFLINE: &str =
    "muted at 80% on panel2: the mark on an offline card whose desks disagree";
const TAKEN_CROSS: &str =
    "on_veil on veil over panel2: the cross on a taken cell under the pointer";

/// How much of its colour saseon's faint rings keep (`draw::empty_ring`, `draw::offline_ring` take the colour and
/// fade it themselves); saseon does not export it. The board draws a join that is down at the same share.
const FAINT_RING: f32 = 0.75;

/// The pairs Burrow's views draw, in the colours and shares the draft gives them.
fn pairs_drawn(theme: &Theme) -> [Pair; 24] {
    let pair = Pair::new;
    // What a translucent fill shows over what it covers, as the pair's ground.
    let over = |under: Hsla, fill: Hsla| under.blend(fill);
    [
        pair(INK_TEXT, theme.ink(), theme.panel(), Need::Text),
        pair(INK_HEAD, theme.ink(), theme.panel2(), Need::Text),
        pair(MUTED_TEXT, theme.muted(), theme.panel(), Need::Text),
        pair(MUTED_ON_PANEL2, theme.muted(), theme.panel2(), Need::Text),
        pair(ACCENT_TEXT, accent_text(theme), theme.panel(), Need::Text),
        pair(
            ACCENT_ON_HEAD,
            accent_text(theme),
            theme.panel2(),
            Need::Text,
        ),
        pair(ONACCENT_TEXT, theme.onaccent(), theme.accent(), Need::Text),
        pair(ONPLATE_TEXT, theme.onplate(), theme.plate(), Need::Text),
        pair(
            ONPLATE_LINE,
            theme.onplate().opacity(0.7),
            theme.plate(),
            Need::Text,
        ),
        pair(
            OVER_NAME,
            theme.ink(),
            over(theme.panel2(), theme.accent().opacity(0.2)),
            Need::Text,
        ),
        pair(INK_MARK, theme.ink(), theme.panel(), Need::Graphic),
        pair(
            FAINT_INK,
            theme.ink().opacity(FAINT_RING),
            theme.panel(),
            Need::Graphic,
        ),
        pair(
            FAINT_ONACCENT,
            theme.onaccent().opacity(FAINT_RING),
            theme.accent(),
            Need::Graphic,
        ),
        pair(MUTED_MARK, theme.muted(), theme.panel(), Need::Graphic),
        pair(ACCENT_MARK, theme.accent(), theme.panel(), Need::Graphic),
        pair(
            ACCENT_ON_PANEL2,
            accent_on_panel2(theme),
            theme.panel2(),
            Need::Graphic,
        ),
        pair(INK_ON_PANEL2, theme.ink(), theme.panel2(), Need::Graphic),
        pair(HAIR_MARK, theme.hair(), theme.panel(), Need::Graphic),
        pair(
            IGNORED_RING,
            theme.muted().opacity(FAINT_RING),
            theme.panel(),
            Need::Graphic,
        ),
        pair(
            DOWN_JOIN,
            theme.muted().opacity(FAINT_RING),
            theme.panel2(),
            Need::Graphic,
        ),
        pair(
            TAKEN_HATCH,
            theme.muted().opacity(0.8),
            theme.panel2(),
            Need::Graphic,
        ),
        // saseon's status mark draws in muted, and the card's icon row shows it at 80%.
        pair(
            DISAGREE_MARK,
            theme.muted().opacity(0.8),
            theme.panel(),
            Need::Graphic,
        ),
        pair(
            DISAGREE_MARK_OFFLINE,
            theme.muted().opacity(0.8),
            theme.panel2(),
            Need::Graphic,
        ),
        pair(
            TAKEN_CROSS,
            Theme::ON_VEIL,
            over(theme.panel2(), Theme::VEIL),
            Need::Graphic,
        ),
    ]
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
