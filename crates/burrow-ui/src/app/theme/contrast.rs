//! The contrast of every pair of colours Burrow's own views pick on saseon's theme tokens, in light and dark, kept as a
//! table (`saseon::testing::contrast_table`). saseon checks the pairs its controls draw; these are the ones Burrow chooses
//! itself. A disabled control, the logo and the lines that only divide (a panel's border, the board's grid, the corner
//! marks) need no contrast (WCAG 2.2, 1.4.3 and 1.4.11), so they are not here.

use std::collections::BTreeSet;

use gpui::Hsla;
use saseon::testing::{self, Need, Pair};
use saseon::theme::{Look, Theme};

use super::SCHEME;

const LOOKS: [(Look, &str); 2] = [(Look::Light, "light"), (Look::Dark, "dark")];

const INK_TEXT: &str = "ink on panel: names, titles, values, the log's lines";
const INK_HEAD: &str = "ink on panel2: the debug window's head";
const MUTED_TEXT: &str =
    "muted on panel: details, micro lines, a log line's time, an offline or placed computer's name";
const MUTED_ON_PANEL2: &str = "muted on panel2: a number field's unit, a join's latency";
const HAIR_TEXT: &str = "hair on panel: an ignored computer's name";
const ONACCENT_TEXT: &str =
    "onaccent on accent: this computer's card, the Place button pressed, a notice's icon";
const ONPLATE_TEXT: &str = "onplate on plate: a notice's name, the chosen port";
const ONPLATE_LINE: &str = "onplate at 70% on plate: a notice's line";
const OVER_NAME: &str =
    "ink on accent at 20% over panel2: the name in the cell a computer is dragged over";
const INK_MARK: &str = "ink on panel: a button's line, the debug window's live ring";
const FAINT_INK: &str = "ink at 60% on panel: the debug window's offline ring";
const FAINT_ONACCENT: &str = "onaccent at 60% on accent: a notice's disconnected ring";
const MUTED_MARK: &str =
    "muted on panel: a closed tab's icon, an OS icon, a quiet button, the placed ring";
const ACCENT_MARK: &str =
    "accent on panel: a new computer's line and ring, the tab dot, a warn mark, the sparkline";
const ACCENT_ON_PANEL2: &str =
    "accent on panel2: the open tab's bar, a free cell's line and mark, a live join";
const INK_ON_PANEL2: &str = "ink on panel2: the open tab's icon";
const HAIR_MARK: &str = "hair on panel: an ignored computer's line and icon, the log's info mark";
const IGNORED_RING: &str = "hair at 60% on panel: an ignored computer's ring";
const HAIR_ON_PANEL2: &str = "hair on panel2: a join that is down";
const TAKEN_HATCH: &str = "muted at 55% on panel2: a taken cell's hatching";
const TAKEN_CROSS: &str =
    "on_veil on veil over panel2: the cross on a taken cell under the pointer";

/// How much of its colour saseon's faint rings keep (`draw::empty_ring`, `draw::offline_ring` take the colour and
/// fade it themselves); saseon does not export it.
const FAINT_RING: f32 = 0.6;

/// The pairs Burrow's views draw, in the colours and shares the draft gives them.
fn pairs_drawn(theme: &Theme) -> [Pair; 21] {
    let pair = |what, fore, back, need| Pair {
        what,
        fore,
        back,
        need,
    };
    // What a translucent fill shows over what it covers, as the pair's ground.
    let over = |under: Hsla, fill: Hsla| under.blend(fill);
    [
        pair(INK_TEXT, theme.ink, theme.panel, Need::Text),
        pair(INK_HEAD, theme.ink, theme.panel2, Need::Text),
        pair(MUTED_TEXT, theme.muted, theme.panel, Need::Text),
        pair(MUTED_ON_PANEL2, theme.muted, theme.panel2, Need::Text),
        pair(HAIR_TEXT, theme.hair, theme.panel, Need::Text),
        pair(ONACCENT_TEXT, theme.onaccent, theme.accent, Need::Text),
        pair(ONPLATE_TEXT, theme.onplate, theme.plate, Need::Text),
        pair(
            ONPLATE_LINE,
            theme.onplate.opacity(0.7),
            theme.plate,
            Need::Text,
        ),
        pair(
            OVER_NAME,
            theme.ink,
            over(theme.panel2, theme.accent.opacity(0.2)),
            Need::Text,
        ),
        pair(INK_MARK, theme.ink, theme.panel, Need::Graphic),
        pair(
            FAINT_INK,
            theme.ink.opacity(FAINT_RING),
            theme.panel,
            Need::Graphic,
        ),
        pair(
            FAINT_ONACCENT,
            theme.onaccent.opacity(FAINT_RING),
            theme.accent,
            Need::Graphic,
        ),
        pair(MUTED_MARK, theme.muted, theme.panel, Need::Graphic),
        pair(ACCENT_MARK, theme.accent, theme.panel, Need::Graphic),
        pair(ACCENT_ON_PANEL2, theme.accent, theme.panel2, Need::Graphic),
        pair(INK_ON_PANEL2, theme.ink, theme.panel2, Need::Graphic),
        pair(HAIR_MARK, theme.hair, theme.panel, Need::Graphic),
        pair(
            IGNORED_RING,
            theme.hair.opacity(FAINT_RING),
            theme.panel,
            Need::Graphic,
        ),
        pair(HAIR_ON_PANEL2, theme.hair, theme.panel2, Need::Graphic),
        pair(
            TAKEN_HATCH,
            theme.muted.opacity(0.55),
            theme.panel2,
            Need::Graphic,
        ),
        pair(
            TAKEN_CROSS,
            Theme::ON_VEIL,
            over(theme.panel2, Theme::VEIL),
            Need::Graphic,
        ),
    ]
}

/// Why a pair is under its need: saseon's light accent is a shade too light on the panels.
const SASEON_ACCENT: &str = "saseon's light accent, bunny-holes/saseon#10";

/// Why a pair is under its need: the draft dims these with `hair` or a share of `muted`.
const DRAFT_DIMS: &str = "the draft's dim marks, #27";

/// The pairs under what they need today, by look, with why and where they are to be fixed. A pair that falls under its
/// need fails the test, and so does one of these once it passes.
const UNDER: [(Look, &str, &str); 11] = [
    (Look::Light, ACCENT_MARK, SASEON_ACCENT),
    (Look::Light, ACCENT_ON_PANEL2, SASEON_ACCENT),
    (Look::Light, HAIR_TEXT, DRAFT_DIMS),
    (Look::Dark, HAIR_TEXT, DRAFT_DIMS),
    (Look::Light, HAIR_MARK, DRAFT_DIMS),
    (Look::Light, IGNORED_RING, DRAFT_DIMS),
    (Look::Dark, IGNORED_RING, DRAFT_DIMS),
    (Look::Light, HAIR_ON_PANEL2, DRAFT_DIMS),
    (Look::Dark, HAIR_ON_PANEL2, DRAFT_DIMS),
    (Look::Light, TAKEN_HATCH, DRAFT_DIMS),
    (Look::Dark, TAKEN_HATCH, DRAFT_DIMS),
];

fn look_named(look: Look) -> &'static str {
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
        table.push_str(&testing::contrast_table(&pairs));
        under.extend(
            pairs
                .iter()
                .filter(|pair| !pair.passes())
                .map(|pair| (look_name, pair.what)),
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
