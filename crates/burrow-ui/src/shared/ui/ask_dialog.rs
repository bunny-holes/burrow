//! The draft's ask dialog (`design/src/lib/components/AskDialog.svelte`): a question before a risky action.

use gpui::{
    App, BoxShadow, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    point, prelude::FluentBuilder as _, px, svg,
};

use crate::shared::a11y::disabled;
use crate::shared::assets::Icon;
use crate::shared::draw::{Cut, plate};
use crate::shared::theme::{DISPLAY, SANS, Theme};

/// What the ask dialog asks, as the draft's `Question`.
pub(crate) struct Question {
    pub(crate) icon: Icon,
    pub(crate) title: SharedString,
    pub(crate) detail: Option<SharedString>,
    /// The word on the button that goes ahead, such as "Remove".
    pub(crate) yes: SharedString,
}

/// The draft's ask dialog, drawn without its action.
#[derive(IntoElement)]
pub(crate) struct AskDialog {
    question: Question,
}

impl AskDialog {
    pub(crate) fn new(question: Question) -> Self {
        Self { question }
    }
}

const WIDTH: f32 = 400.;
/// The corner the dialog has cut.
const CUT: f32 = 18.;
/// The draft's 1px border, which the plate draws without taking room, so the box keeps this much for it.
const BORDER: f32 = 1.;
/// The draft's `rgb(0 0 0 / .35)` shadow's drop and spread.
const SHADOW_DROP: f32 = 24.;
const SHADOW_BLUR: f32 = 48.;

const BODY_PADDING: f32 = 20.;
const BODY_GAP: f32 = 16.;
const ICON_BOX: f32 = 48.;
const ICON: f32 = 24.;
/// The draft's `pt-0.5` under the icon box's top.
const TEXT_TOP: f32 = 2.;
const TITLE_SIZE: f32 = 20.;
const TITLE_LINE_HEIGHT: f32 = 25.;
const DETAIL_TOP: f32 = 6.;
const DETAIL_SIZE: f32 = 14.;
const DETAIL_LINE_HEIGHT: f32 = 21.;

const FOOTER_PADDING: f32 = 12.;
const FOOTER_GAP: f32 = 8.;

/// The draft's `.cmd`: 36px high, 16px at the sides and a 1px border, 14px text, an icon of 16px.
const COMMAND_HEIGHT: f32 = 36.;
const COMMAND_PADDING: f32 = 16.;
const COMMAND_BORDER: f32 = 1.;
const COMMAND_GAP: f32 = 8.;
const COMMAND_TEXT: f32 = 14.;
const COMMAND_ICON: f32 = 16.;
/// The go-ahead button sits in the dialog's cut corner, so it takes the draft's `cut-br-9`.
const COMMAND_CUT: f32 = 9.;

impl RenderOnce for AskDialog {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let Question {
            icon,
            title,
            detail,
            yes,
        } = self.question;
        div()
            .id("ask")
            .role(Role::Dialog)
            .aria_label(title.clone())
            .debug_selector(|| "ask".to_owned())
            .relative()
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .p(px(BORDER))
            .text_color(theme.ink)
            // The box shadow is a rectangle, so it ignores the cut corner that the draft's shadow follows.
            .shadow(vec![BoxShadow {
                color: theme.deep_shadow,
                offset: point(px(0.), px(SHADOW_DROP)),
                blur_radius: px(SHADOW_BLUR),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(plate(
                Cut::bottom_right(CUT),
                Some(theme.panel),
                Some(theme.ink),
            ))
            .child(body(icon, title, detail, theme))
            .child(footer(icon, yes, theme))
    }
}

fn body(
    icon: Icon,
    title: SharedString,
    detail: Option<SharedString>,
    theme: Theme,
) -> impl IntoElement {
    div()
        .flex()
        .items_start()
        .gap(px(BODY_GAP))
        .p(px(BODY_PADDING))
        .child(
            div()
                .debug_selector(|| "ask-icon".to_owned())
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
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pt(px(TEXT_TOP))
                .child(heading(title))
                .when_some(detail, |words, detail| words.child(sentence(detail, theme))),
        )
}

fn heading(title: SharedString) -> impl IntoElement {
    div()
        .id("ask-title")
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(title.clone())
        .debug_selector(|| "ask-title".to_owned())
        .font_family(DISPLAY)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(TITLE_SIZE))
        .line_height(px(TITLE_LINE_HEIGHT))
        .child(title)
}

fn sentence(detail: SharedString, theme: Theme) -> impl IntoElement {
    div()
        .debug_selector(|| "ask-detail".to_owned())
        .mt(px(DETAIL_TOP))
        .font_family(SANS)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(DETAIL_SIZE))
        .line_height(px(DETAIL_LINE_HEIGHT))
        .text_color(theme.muted)
        .child(detail)
}

/// The two answers: Cancel, which is the safe one, and the one that goes ahead. They are drawn only.
fn footer(icon: Icon, yes: SharedString, theme: Theme) -> impl IntoElement {
    div()
        .flex()
        .justify_end()
        .gap(px(FOOTER_GAP))
        .p(px(FOOTER_PADDING))
        .border_t_1()
        .border_color(theme.hair)
        .child(command(
            "ask-cancel",
            Icon::Close,
            "Cancel".into(),
            theme.ink,
            None,
        ))
        .child(command(
            "ask-yes",
            icon,
            yes,
            theme.onaccent,
            Some(theme.accent),
        ))
}

/// A button of the draft's `.cmd`. With a `fill` it is the primary one: filled and cut at its corner. Without,
/// it is the ghost one: only its text and icon. It does nothing yet: no press, no focus, no hover, and a screen
/// reader is told it is disabled.
fn command(
    id: &'static str,
    icon: Icon,
    label: SharedString,
    color: Hsla,
    fill: Option<Hsla>,
) -> impl IntoElement {
    disabled(
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .debug_selector(|| id.to_owned())
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(COMMAND_GAP))
            .h(px(COMMAND_HEIGHT))
            // The draft's 1px border is drawn by the plate, which fills its parent's padding box, so the box keeps the
            // 1px as padding and the plate stands on the whole of it.
            .px(px(COMMAND_BORDER + COMMAND_PADDING))
            .whitespace_nowrap()
            .font_family(SANS)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(COMMAND_TEXT))
            .line_height(px(COMMAND_TEXT))
            .text_color(color)
            .when_some(fill, |button, fill| {
                button.child(plate(
                    Cut::bottom_right(COMMAND_CUT),
                    Some(fill),
                    Some(fill),
                ))
            })
            .child(
                svg()
                    .path(icon.path())
                    .size(px(COMMAND_ICON))
                    .flex_none()
                    .text_color(color),
            )
            .child(label),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Context, Element as _, Pixels, Render, TestAppContext, VisualTestContext};
    use serde_json::Value;

    use super::*;

    /// Draws the dialog every time it is asked to, since a render consumes it.
    struct Probe {
        make: fn() -> Question,
    }

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .absolute()
                .left(px(100.))
                .top(px(100.))
                .flex()
                .items_start()
                .child(AskDialog::new((self.make)()))
        }
    }

    fn drawn(cx: &mut TestAppContext, make: fn() -> Question) -> VisualTestContext {
        cx.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = cx.add_window_view(|_, _| Probe { make });
        let window: VisualTestContext = window.clone();
        window.run_until_parked();
        window
    }

    fn change_the_port() -> Question {
        Question {
            icon: Icon::Port,
            title: "Change the port?".into(),
            detail: Some(
                "Connected computers drop for a moment and come back on the new port.".into(),
            ),
            yes: "Change".into(),
        }
    }

    fn without_detail() -> Question {
        Question {
            detail: None,
            ..change_the_port()
        }
    }

    fn the_dialog(window: &mut VisualTestContext) -> Bounds<Pixels> {
        window.debug_bounds("ask").expect("the dialog is drawn")
    }

    /// Where a part stands, from the dialog's top left, as (x, y, width, height).
    fn part_of(window: &mut VisualTestContext, selector: &'static str) -> [f32; 4] {
        let dialog = the_dialog(window);
        let part = window
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is drawn"));
        [
            part.origin.x - dialog.origin.x,
            part.origin.y - dialog.origin.y,
            part.size.width,
            part.size.height,
        ]
        .map(f32::from)
    }

    fn assert_near(actual: f32, expected: f32, what: &str) {
        assert!(
            (actual - expected).abs() <= 0.5,
            "{what} is {actual}, the draft has {expected}"
        );
    }

    /// The tree of the window, as GPUI dumps it for a screen reader's first look.
    fn nodes_of(window: &mut VisualTestContext) -> Vec<Value> {
        window.simulate_accessibility_activation();
        window.run_until_parked();
        let dump = window
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("GPUI dumps the tree");
        let tree: Value = serde_json::from_str(&dump).expect("the dump is JSON");
        tree["nodes"]
            .as_object()
            .expect("the dump has nodes")
            .values()
            .cloned()
            .collect()
    }

    fn named<'a>(nodes: &'a [Value], role: &str, label: &str) -> Option<&'a Value> {
        nodes
            .iter()
            .find(|node| node["aria"]["role"] == role && node["aria"]["label"] == label)
    }

    #[gpui::test]
    fn the_dialog_is_the_drafts_width_and_stands_on_its_parts(cx: &mut TestAppContext) {
        let mut window = drawn(cx, without_detail);

        let dialog = the_dialog(&mut window);

        // The test text system gives the title one line: 1 + 20 + 48 + 20 (the icon is taller than the title) + 1 +
        // 12 + 36 + 12 + 1, with the line under the body.
        assert_near(dialog.size.width.into(), 400., "the dialog's width");
        assert_near(dialog.size.height.into(), 151., "the dialog's height");
        let icon = part_of(&mut window, "ask-icon");
        for (actual, expected) in icon.into_iter().zip([21., 21., 48., 48.]) {
            assert_near(actual, expected, "the icon box");
        }
    }

    #[gpui::test]
    fn the_buttons_stand_at_the_right(cx: &mut TestAppContext) {
        let mut window = drawn(cx, without_detail);

        let cancel = part_of(&mut window, "ask-cancel");
        let yes = part_of(&mut window, "ask-yes");

        // Under 1 + 88 of body and the 1px line, 12px of padding; 387 is 400 less the line and the padding.
        assert_near(yes[0] + yes[2], 387., "the yes button's right edge");
        assert_near(yes[1], 102., "the yes button's top");
        assert_near(yes[3], 36., "the yes button's height");
        assert_near(
            cancel[0] + cancel[2] + 8.,
            yes[0],
            "the gap between the buttons",
        );
        assert_near(cancel[1], yes[1], "the cancel button's top");
        assert_near(cancel[3], 36., "the cancel button's height");
    }

    #[gpui::test]
    fn the_buttons_are_drawn_only(cx: &mut TestAppContext) {
        let mut window = drawn(cx, change_the_port);

        let nodes = nodes_of(&mut window);

        for name in ["Cancel", "Change"] {
            let button = named(&nodes, "Button", name)
                .unwrap_or_else(|| panic!("the tree has a button named {name}"));
            assert_eq!(button["aria"]["role"], "Button");
        }
        assert!(named(&nodes, "Dialog", "Change the port?").is_some());
        assert!(named(&nodes, "Heading", "Change the port?").is_some());
    }

    /// GPUI's dump leaves out the disabled flag, so it is read from the node each button writes.
    #[test]
    fn both_buttons_tell_assistive_technology_they_are_disabled() {
        for (id, name, fill) in [
            ("ask-cancel", "Cancel", None),
            ("ask-yes", "Change", Some(Theme::light().accent)),
        ] {
            let mut node = accesskit::Node::new(Role::Button);

            command(id, Icon::Port, name.into(), Theme::light().ink, fill)
                .into_element()
                .write_a11y_info(&mut node);

            assert_eq!(node.label(), Some(name));
            assert!(node.is_disabled(), "{name} does nothing yet");
        }
    }

    /// The test text system measures every letter at 0.6em, which folds the detail onto three lines. The platform's
    /// own text system and the bundled fonts give the draft's two.
    #[cfg(target_os = "macos")]
    #[test]
    fn with_the_real_fonts_the_port_question_is_the_drafts_size() {
        let mut app = gpui::TestAppContext::build_with_text_system(
            gpui::TestDispatcher::new(0),
            None,
            std::sync::Arc::new(gpui_platform_apple::AppleTextSystem::new()),
        );
        app.update(crate::shared::assets::load_fonts);
        app.update(|cx| cx.set_global(Theme::light()));
        let (_probe, window) = app.add_window_view(|_, _| Probe {
            make: change_the_port,
        });
        window.run_until_parked();

        let dialog = the_dialog(window);
        assert_near(dialog.size.width.into(), 400., "the dialog's width");
        assert_near(dialog.size.height.into(), 178., "the dialog's height");
        let [_, detail_top, _, detail_height] = part_of(window, "ask-detail");
        assert_near(detail_top, 54., "the detail's top");
        assert_near(detail_height, 42., "the detail's height");
        let cancel = part_of(window, "ask-cancel");
        let yes = part_of(window, "ask-yes");
        // GPUI rounds a measured text width to a whole pixel, where the draft keeps its fraction.
        for (actual, expected, what) in [
            (cancel[0], 169.53, "Cancel's x"),
            (cancel[2], 101.94, "Cancel's width"),
            (yes[0], 279.47, "the yes button's x"),
            (yes[2], 107.53, "the yes button's width"),
        ] {
            assert!(
                (actual - expected).abs() <= 1.,
                "{what} is {actual}, the draft has {expected}"
            );
        }
        assert_near(yes[1], 129., "the yes button's top");
    }

    #[gpui::test]
    fn with_no_detail_the_title_stands_alone(cx: &mut TestAppContext) {
        let mut window = drawn(cx, without_detail);

        assert!(window.debug_bounds("ask-title").is_some());
        assert!(window.debug_bounds("ask-detail").is_none());
    }

    #[gpui::test]
    fn a_detail_is_drawn_under_the_title(cx: &mut TestAppContext) {
        let mut window = drawn(cx, change_the_port);

        let title = part_of(&mut window, "ask-title");
        let detail = part_of(&mut window, "ask-detail");

        assert_near(title[0], 85., "the title's x");
        assert_near(title[2], 294., "the title's width");
        assert_near(detail[0], 85., "the detail's x");
        // 25px of title and 6px of space under it.
        assert_near(detail[1], title[1] + 25. + 6., "the detail's top");
    }
}
