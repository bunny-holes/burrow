//! The draft's `Toast` (`design/src/lib/components/Toast.svelte`): the short answer to what the user just did.

use gpui::{
    App, BoxShadow, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    point, px, svg,
};

use crate::shared::assets::Icon;
use crate::shared::draw::{Cut, plate};
use crate::shared::theme::{MONO, Theme};

/// The draft's toast: a short answer to what the user just did, floating over the window for a moment. An icon, then
/// a few short parts such as a cell and a name, split by lines. It cannot be pressed.
#[derive(IntoElement)]
pub(crate) struct Toast {
    icon: Icon,
    parts: Vec<SharedString>,
    say: SharedString,
}

impl Toast {
    /// `say` is the same thing as a sentence, for a screen reader: the parts and the icon are not read.
    pub(crate) fn new(icon: Icon, say: impl Into<SharedString>) -> Self {
        Self {
            icon,
            parts: Vec::new(),
            say: say.into(),
        }
    }

    pub(crate) fn part(mut self, part: impl Into<SharedString>) -> Self {
        self.parts.push(part.into());
        self
    }
}

/// The draft's `border` is the plate's own colour, so it only takes this much room.
const BORDER: f32 = 1.;
/// The corner the toast has cut.
const CUT: f32 = 9.;
const ICON_BOX: f32 = 32.;
const ICON: f32 = 18.;
/// The draft's `gap-3`: between the icon box, the parts and the lines.
const GAP: f32 = 12.;
const PADDING_Y: f32 = 8.;
const PADDING_LEFT: f32 = 8.;
const PADDING_RIGHT: f32 = 20.;
const TEXT_SIZE: f32 = 14.;
const TEXT_LINE_HEIGHT: f32 = 21.;
const RULE_HEIGHT: f32 = 16.;
/// The draft's `bg-onplate/30`.
const RULE_OPACITY: f32 = 0.3;

impl RenderOnce for Toast {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let mut row = div()
            .id("toast")
            .role(Role::Status)
            .aria_label(self.say)
            .debug_selector(|| "toast".to_owned())
            .relative()
            .flex()
            .items_center()
            .gap(px(GAP))
            .py(px(BORDER + PADDING_Y))
            .pl(px(BORDER + PADDING_LEFT))
            .pr(px(BORDER + PADDING_RIGHT))
            .text_color(theme.onplate)
            // The box shadow is a rectangle, so it ignores the cut corner that the draft's shadow follows.
            .shadow(vec![BoxShadow {
                color: theme.shadow,
                offset: point(px(0.), px(10.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(plate(Cut::bottom_right(CUT), Some(theme.plate), None))
            .child(icon_box(self.icon, theme));
        for (index, part) in self.parts.into_iter().enumerate() {
            if index > 0 {
                row = row.child(rule(theme));
            }
            row = row.child(text(index, part));
        }
        row
    }
}

fn icon_box(icon: Icon, theme: Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "toast-icon".to_owned())
        .size(px(ICON_BOX))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.accent)
        .child(
            svg()
                .path(icon.path())
                .size(px(ICON))
                .flex_none()
                .text_color(theme.onaccent),
        )
}

fn text(index: usize, part: SharedString) -> impl IntoElement {
    div()
        .debug_selector(move || format!("toast-part-{index}"))
        .flex_none()
        .whitespace_nowrap()
        .font_family(MONO)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_HEIGHT))
        .child(part)
}

/// The line between two parts.
fn rule(theme: Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "toast-rule".to_owned())
        .w(px(1.))
        .h(px(RULE_HEIGHT))
        .flex_none()
        .bg(theme.onplate.opacity(RULE_OPACITY))
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Pixels, Render, TestAppContext, VisualTestContext};
    use serde_json::Value;

    use super::*;

    /// Draws the toast every time it is asked to, since a render consumes it.
    struct Probe {
        make: fn() -> Toast,
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .absolute()
                .left(px(100.))
                .top(px(100.))
                .flex()
                .items_start()
                .child((self.make)())
        }
    }

    fn drawn(cx: &mut TestAppContext, make: fn() -> Toast) -> VisualTestContext {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = cx.add_window_view(|_, _| Probe { make });
        let window: VisualTestContext = window.clone();
        window.run_until_parked();
        window
    }

    fn port_is_automatic() -> Toast {
        Toast::new(Icon::Port, "Port is now automatic.").part("24800")
    }

    /// Where a part stands, from the toast's top left, as (x, y, width, height).
    fn part_of(window: &mut VisualTestContext, selector: &'static str) -> [f32; 4] {
        let toast = window.debug_bounds("toast").expect("the toast is drawn");
        let part = window
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is drawn"));
        [
            part.origin.x - toast.origin.x,
            part.origin.y - toast.origin.y,
            part.size.width,
            part.size.height,
        ]
        .map(f32::from)
    }

    fn assert_near(actual: [f32; 4], expected: [f32; 4], what: &str) {
        for ((name, actual), expected) in ["x", "y", "width", "height"]
            .into_iter()
            .zip(actual)
            .zip(expected)
        {
            assert!(
                (actual - expected).abs() <= 0.5,
                "{what}'s {name} is {actual}, the draft has {expected}"
            );
        }
    }

    #[gpui::test]
    fn the_toast_is_the_drafts_size(cx: &mut TestAppContext) {
        let mut window = drawn(cx, port_is_automatic);

        let toast: Bounds<Pixels> = window.debug_bounds("toast").expect("the toast is drawn");

        // The test text system measures every letter at 0.6em: 1 + 8 + 32 + 12 + 5 * 8.4 + 20 + 1.
        assert_near(
            [0., 0., toast.size.width.into(), toast.size.height.into()],
            [0., 0., 116., 50.],
            "the toast",
        );
        assert_near(
            part_of(&mut window, "toast-icon"),
            [9., 9., 32., 32.],
            "the icon box",
        );
        let first = part_of(&mut window, "toast-part-0");
        assert!(
            (first[0] - 53.).abs() <= 0.5,
            "the first part's x is {}",
            first[0]
        );
        assert!(
            (first[1] - 14.5).abs() <= 0.5,
            "the first part's y is {}",
            first[1]
        );
        assert!((first[3] - 21.).abs() <= 0.5, "the part is a line of 21px");
    }

    #[gpui::test]
    fn parts_are_split_by_a_line(cx: &mut TestAppContext) {
        let mut window = drawn(cx, || port_is_automatic().part("Auto"));

        let rule = part_of(&mut window, "toast-rule");
        let before = part_of(&mut window, "toast-part-0");
        let after = part_of(&mut window, "toast-part-1");

        assert!(
            (rule[2] - 1.).abs() <= 0.5,
            "the line is {}px wide",
            rule[2]
        );
        assert!(
            (rule[3] - 16.).abs() <= 0.5,
            "the line is {}px high",
            rule[3]
        );
        // A gap of 12px on each side of the line, and the line in the middle of the 50px box.
        assert!((rule[0] - (before[0] + before[2] + 12.)).abs() <= 0.5);
        assert!((after[0] - (rule[0] + rule[2] + 12.)).abs() <= 0.5);
        assert!((rule[1] + rule[3] / 2. - 25.).abs() <= 0.5);
    }

    #[gpui::test]
    fn one_part_has_no_line(cx: &mut TestAppContext) {
        let mut window = drawn(cx, port_is_automatic);

        assert!(window.debug_bounds("toast-rule").is_none());
    }

    #[gpui::test]
    fn the_toast_says_its_sentence(cx: &mut TestAppContext) {
        let mut window = drawn(cx, port_is_automatic);

        window.simulate_accessibility_activation();
        window.run_until_parked();
        let dump = window
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("GPUI dumps the tree");
        let tree: Value = serde_json::from_str(&dump).expect("the dump is JSON");
        let nodes: Vec<&Value> = tree["nodes"]
            .as_object()
            .expect("the dump has nodes")
            .values()
            .collect();

        let said: Vec<&Value> = nodes
            .iter()
            .copied()
            .filter(|node| node["aria"]["role"] == "Status")
            .collect();
        assert_eq!(said.len(), 1);
        // The icon and the parts are the draft's `aria-hidden`: the sentence is the only thing read.
        assert_eq!(nodes.len(), 2, "the window and the status, no more");
        assert_eq!(said[0]["aria"]["label"], "Port is now automatic.");
    }
}
