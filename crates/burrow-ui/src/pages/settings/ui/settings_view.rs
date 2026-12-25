use saseon::Disableable as _;
use saseon::IconName;
use saseon::a11y::static_text;
use saseon::draw::{Corner, Cut, marks_inside_plate, plate};
use saseon::label::Label;
use saseon::switch::Switch;
use saseon::theme::{DISPLAY, Theme};
use saseon::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
    svg,
};

use super::controls::{labelled_number, number_field, port_choice, range_box};

/// What the Port setting shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum PortLook {
    /// The core has no port yet (slice 2): neither choice is checked and the range box shows "—".
    #[default]
    Unknown,
    /// Burrow takes a free port of the range, and the other computer finds it by itself.
    #[cfg_attr(
        not(debug_assertions),
        expect(
            dead_code,
            reason = "the core has no port until slice 2, so only the Library draws it"
        )
    )]
    Auto { first: u16, last: u16 },
    /// The one port the user chose.
    #[cfg_attr(
        not(debug_assertions),
        expect(
            dead_code,
            reason = "the core has no port until slice 2, so only the Library draws it"
        )
    )]
    Manual(u16),
}

/// What the settings page shows. The default is what the app shows while the core has no settings (until `Store`):
/// no port, empty fields, and every switch off, which is true while no feature stands behind them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent switches, each one the draft's own; none depends on another"
)]
pub(crate) struct SettingsState {
    pub(crate) port: PortLook,
    pub(crate) wait_at_edge_ms: Option<u32>,
    pub(crate) double_tap_ms: Option<u32>,
    pub(crate) relative_movement: bool,
    pub(crate) scroll_lock_keeps_cursor: bool,
    pub(crate) share_clipboard: bool,
    pub(crate) too_big_notice: bool,
}

/// How much the top right corner of a section is cut: the draft's `cut-tr-14`.
const SECTION_CUT: f32 = 14.;
/// The section's 1px line and the draft's 20px of padding.
const SECTION_PADDING: f32 = 21.;
const TITLE_SIZE: f32 = 18.;

/// The draft's settings: three sections, in two columns, of the few things Burrow cannot settle by itself. Every control is
/// drawn only: each comes with the feature it sets.
#[derive(IntoElement)]
pub(crate) struct SettingsView {
    state: SettingsState,
}

impl SettingsView {
    pub(crate) fn new(state: SettingsState) -> Self {
        Self { state }
    }
}

impl RenderOnce for SettingsView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let state = self.state;
        div()
            .debug_selector(|| "settings".into())
            .w_full()
            .grid()
            .grid_cols(2)
            .content_start()
            .gap(px(20.))
            .child(section(
                "settings-network",
                IconName::Port,
                "Network",
                network(state.port, &theme),
                &theme,
            ))
            .child(section(
                "settings-switching",
                IconName::Cursor,
                "Switching screens",
                switching(&state, &theme),
                &theme,
            ))
            .child(section(
                "settings-clipboard",
                IconName::Clipboard,
                "Clipboard",
                clipboard(&state),
                &theme,
            ))
    }
}

/// A section: a cut-corner plate with its crosshairs, a title and a body.
fn section(
    id: &'static str,
    icon: IconName,
    title: &'static str,
    body: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(20.))
        .p(px(SECTION_PADDING))
        .child(plate(
            Cut::top_right(SECTION_CUT),
            Some(theme.panel()),
            Some(theme.hair()),
        ))
        .child(marks_inside_plate(
            &[Corner::TopLeft, Corner::BottomRight, Corner::BottomLeft],
            theme.hair(),
        ))
        .child(title_line(id, icon, title, theme))
        .child(body)
}

fn title_line(
    id: &'static str,
    icon: IconName,
    title: &'static str,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Heading)
        .aria_level(3)
        .aria_label(title)
        .flex()
        .items_center()
        .gap(px(10.))
        .font_family(DISPLAY)
        .text_size(px(TITLE_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(TITLE_SIZE * 1.5))
        .text_color(theme.ink())
        .child(
            svg()
                .path(icon.path())
                .size(px(22.))
                .flex_none()
                .text_color(theme.ink()),
        )
        .child(SharedString::from(title))
}

fn network(port: PortLook, theme: &Theme) -> impl IntoElement {
    // Auto only says the range and Manual shows the field: the draft stacks both in one place, 38px high.
    let place: AnyElement = match port {
        PortLook::Manual(number) => number_field(
            "settings-port-number",
            "Port number",
            Some(u32::from(number)),
            "TCP",
            theme,
        )
        .into_any_element(),
        PortLook::Auto { .. } | PortLook::Unknown => range_box(port, theme),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(30.))
                .child(static_text(
                    "settings-port-name",
                    "Port",
                    Label::micro("PORT").text_color(theme.muted()),
                ))
                .child(port_choice(port, theme)),
        )
        .child(place)
}

fn switching(state: &SettingsState, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap(px(16.))
                .child(labelled_number(
                    "settings-wait",
                    "Wait at the edge",
                    state.wait_at_edge_ms,
                    "MS",
                    theme,
                ))
                .child(labelled_number(
                    "settings-tap",
                    "Double tap within",
                    state.double_tap_ms,
                    "MS",
                    theme,
                )),
        )
        .child(
            Switch::new("Relative mouse movement")
                .label("Relative mouse movement")
                .icon(IconName::Cursor)
                .checked(state.relative_movement),
        )
        .child(
            Switch::new("Scroll Lock keeps the cursor here")
                .label("Scroll Lock keeps the cursor here")
                .icon(IconName::Keycap)
                .checked(state.scroll_lock_keeps_cursor),
        )
}

fn clipboard(state: &SettingsState) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(
            Switch::new("Share the clipboard")
                .label("Share the clipboard")
                .icon(IconName::Clipboard)
                .checked(state.share_clipboard),
        )
        // The draft's rule: the notice is about the clipboard that is shared, so it is dimmed while none is.
        .child(
            Switch::new("Tell me when it is too big to share")
                .label("Tell me when it is too big to share")
                .icon(IconName::Warn)
                .checked(state.too_big_notice)
                .disabled(!state.share_clipboard),
        )
}

#[cfg(test)]
mod tests {
    use saseon::{Context, Element as _, Render, TestAppContext, VisualTestContext};
    use serde_json::Value;

    use super::super::controls::{field, radio};
    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

    struct Page(SettingsState);

    impl Render for Page {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(1198.)).child(SettingsView::new(self.0.clone()))
        }
    }

    /// The draft's own values, as the Library draws them.
    fn draft_values() -> SettingsState {
        SettingsState {
            port: PortLook::Auto {
                first: 24800,
                last: 24809,
            },
            wait_at_edge_ms: Some(250),
            double_tap_ms: Some(0),
            relative_movement: false,
            scroll_lock_keeps_cursor: true,
            share_clipboard: true,
            too_big_notice: true,
        }
    }

    /// The tree of the page in a window, as GPUI dumps it for a screen reader's first look.
    fn nodes_of(cx: &mut TestAppContext, state: SettingsState) -> Vec<Value> {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (_page, window) = cx.add_window_view(|_, _| Page(state));
        let mut window: VisualTestContext = window.clone();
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

    fn named<'a>(nodes: &'a [Value], role: &str, label: &str) -> &'a Value {
        nodes
            .iter()
            .find(|node| node["aria"]["role"] == role && node["aria"]["label"] == label)
            .unwrap_or_else(|| panic!("the tree has {role} {label}"))
    }

    fn with_role<'a>(nodes: &'a [Value], role: &'a str) -> impl Iterator<Item = &'a Value> {
        nodes
            .iter()
            .filter(move |node| node["aria"]["role"] == role)
    }

    #[saseon::test]
    fn the_draft_values_show_in_the_controls(cx: &mut TestAppContext) {
        let nodes = nodes_of(cx, draft_values());

        assert_eq!(
            named(&nodes, "RadioButton", "Auto")["aria"]["toggled"],
            "True"
        );
        assert_eq!(
            named(&nodes, "RadioButton", "Manual")["aria"]["toggled"],
            "False"
        );
        assert_eq!(
            named(&nodes, "SpinButton", "Wait at the edge")["aria"]["numeric_value"],
            250.0
        );
        assert_eq!(
            named(&nodes, "SpinButton", "Double tap within")["aria"]["numeric_value"],
            0.0
        );
        let switches: Vec<&Value> = with_role(&nodes, "Switch").collect();
        assert_eq!(switches.len(), 4);
        for (name, on) in [
            ("Relative mouse movement", "False"),
            ("Scroll Lock keeps the cursor here", "True"),
            ("Share the clipboard", "True"),
            ("Tell me when it is too big to share", "True"),
        ] {
            assert_eq!(
                named(&nodes, "Switch", name)["aria"]["toggled"],
                on,
                "{name}"
            );
        }
        assert!(
            with_role(&nodes, "Group").any(|node| node["aria"]["label"]
                .as_str()
                .is_some_and(|label| label.starts_with("24800\u{2013}24809"))),
            "the range is in the tree"
        );
    }

    #[saseon::test]
    fn with_no_settings_from_the_core_nothing_is_checked_and_no_field_has_a_value(
        cx: &mut TestAppContext,
    ) {
        let nodes = nodes_of(cx, SettingsState::default());

        assert_eq!(
            named(&nodes, "RadioButton", "Auto")["aria"]["toggled"],
            "False"
        );
        assert_eq!(
            named(&nodes, "RadioButton", "Manual")["aria"]["toggled"],
            "False"
        );
        for name in ["Wait at the edge", "Double tap within"] {
            assert!(
                named(&nodes, "SpinButton", name)["aria"]["numeric_value"].is_null(),
                "{name} has no value"
            );
        }
        let switches: Vec<&Value> = with_role(&nodes, "Switch").collect();
        assert_eq!(switches.len(), 4);
        assert!(
            switches
                .iter()
                .all(|node| node["aria"]["toggled"] == "False")
        );
        assert!(
            nodes.iter().all(|node| !node["aria"]["label"]
                .as_str()
                .is_some_and(|label| label.starts_with("24800"))),
            "no port is made up"
        );
    }

    #[saseon::test]
    fn a_manual_port_shows_its_number(cx: &mut TestAppContext) {
        let nodes = nodes_of(
            cx,
            SettingsState {
                port: PortLook::Manual(24800),
                ..SettingsState::default()
            },
        );

        assert_eq!(
            named(&nodes, "SpinButton", "Port number")["aria"]["numeric_value"],
            24800.0
        );
        assert_eq!(
            named(&nodes, "RadioButton", "Manual")["aria"]["toggled"],
            "True"
        );
        assert_eq!(
            named(&nodes, "RadioButton", "Auto")["aria"]["toggled"],
            "False"
        );
        assert_eq!(
            with_role(&nodes, "Group").count(),
            0,
            "the range box is not drawn"
        );
    }

    #[saseon::test]
    fn every_control_has_a_name(cx: &mut TestAppContext) {
        let nodes = nodes_of(cx, draft_values());

        for role in ["Switch", "RadioButton", "SpinButton"] {
            let controls: Vec<&Value> = with_role(&nodes, role).collect();
            assert!(!controls.is_empty(), "the page has {role}");
            for control in controls {
                assert!(
                    control["aria"]["label"]
                        .as_str()
                        .is_some_and(|label| !label.is_empty()),
                    "a {role} has no name: {control}"
                );
            }
        }
    }

    #[test]
    fn the_controls_are_drawn_only() {
        let theme = Theme::new(&Scheme::SASEON, ThemeMode::Light);
        let mut radio_node = accesskit::Node::new(Role::RadioButton);
        radio("Auto", true, &theme)
            .into_element()
            .write_a11y_info(&mut radio_node);
        let mut field_node = accesskit::Node::new(Role::SpinButton);
        field("settings-wait", "Wait at the edge", Some(250), &theme)
            .into_element()
            .write_a11y_info(&mut field_node);

        assert!(radio_node.is_disabled());
        assert_eq!(radio_node.label(), Some("Auto"));
        assert!(field_node.is_disabled());
        assert_eq!(field_node.label(), Some("Wait at the edge"));
    }
}
