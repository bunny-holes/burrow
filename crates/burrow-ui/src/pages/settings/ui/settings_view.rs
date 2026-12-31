use saseon::a11y::static_text;
use saseon::form::{field, v_form};
use saseon::group_box::{GroupBox, GroupBoxVariants as _};
use saseon::space::Space;
use saseon::switch::Switch;
use saseon::text::Step;
use saseon::theme::Tone;
use saseon::{
    ActiveTheme as _, App, Disableable as _, IconName, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Styled as _, ThemeStyled as _, Window, div,
};

use super::controls::{NumberField, PortRange, port_choice};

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

/// Empty fields and unavailable controls stay that way until the core has a value.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent switches, each one the draft's own; none depends on another"
)]
pub(crate) struct SettingsState {
    pub(crate) automatic_updates: Option<bool>,
    pub(crate) update_detail: &'static str,
    pub(crate) port: PortLook,
    pub(crate) wait_at_edge_ms: Option<u32>,
    pub(crate) double_tap_ms: Option<u32>,
    pub(crate) relative_movement: bool,
    pub(crate) scroll_lock_keeps_cursor: bool,
    pub(crate) share_clipboard: bool,
    pub(crate) too_big_notice: bool,
}

pub(crate) struct SettingsActions {
    pub(crate) automatic_updates: Box<dyn Fn(bool)>,
}

#[derive(IntoElement)]
pub(crate) struct SettingsView {
    state: SettingsState,
    actions: SettingsActions,
}

impl SettingsView {
    pub(crate) fn new(state: SettingsState, actions: SettingsActions) -> Self {
        Self { state, actions }
    }
}

impl RenderOnce for SettingsView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        div()
            .debug_selector(|| "settings".into())
            .w_full()
            .grid()
            .grid_cols(2)
            .content_start()
            .gap_by(Space::Section)
            .child(network(state.port))
            .child(switching(&state))
            .child(clipboard(&state))
            .child(updates(&state, self.actions, cx))
    }
}

fn section(id: &'static str, title: &'static str) -> GroupBox {
    GroupBox::new()
        .id(id)
        .outline()
        .title(title)
        .accessibility_label(title)
}

fn updates(state: &SettingsState, actions: SettingsActions, cx: &App) -> GroupBox {
    section("settings-updates", "Updates")
        .child(
            Switch::new("settings-automatic-updates")
                .label("Automatic updates")
                .icon(IconName::Refresh)
                .checked(state.automatic_updates.unwrap_or(false))
                .disabled(state.automatic_updates.is_none())
                .on_change(move |enabled, _, _| (actions.automatic_updates)(*enabled)),
        )
        .child(static_text(
            "settings-update-detail",
            state.update_detail,
            div()
                .step(Step::Small)
                .tone(Tone::Muted, cx.theme())
                .child(state.update_detail),
        ))
}

fn network(port: PortLook) -> GroupBox {
    // Auto only says the range and Manual shows the field.
    let place = match port {
        PortLook::Manual(number) => NumberField {
            id: "settings-port-number",
            name: "Port number",
            value: Some(u32::from(number)),
            unit: "TCP",
        }
        .into_any_element(),
        PortLook::Auto { .. } | PortLook::Unknown => PortRange(port).into_any_element(),
    };
    section("settings-network", "Network").child(
        v_form()
            .id("settings-network-fields")
            // In a row, so the choice is as wide as its words.
            .child(
                field()
                    .label("Port")
                    .child(div().flex().child(port_choice(port))),
            )
            .child(field().child(place)),
    )
}

fn switching(state: &SettingsState) -> GroupBox {
    let number = |id, name, value| {
        field().label(name).child(NumberField {
            id,
            name,
            value,
            unit: "ms",
        })
    };
    section("settings-switching", "Switching screens")
        .child(
            v_form()
                .id("settings-switching-fields")
                .columns(2)
                .child(number(
                    "settings-wait",
                    "Wait at the edge",
                    state.wait_at_edge_ms,
                ))
                .child(number(
                    "settings-tap",
                    "Double tap within",
                    state.double_tap_ms,
                )),
        )
        .child(
            Switch::new("settings-relative")
                .label("Relative mouse movement")
                .icon(IconName::Cursor)
                .checked(state.relative_movement),
        )
        .child(
            Switch::new("settings-scroll-lock")
                .label("Scroll Lock keeps the cursor here")
                .icon(IconName::Keycap)
                .checked(state.scroll_lock_keeps_cursor),
        )
}

fn clipboard(state: &SettingsState) -> GroupBox {
    section("settings-clipboard", "Clipboard")
        .child(
            Switch::new("settings-share-clipboard")
                .label("Share the clipboard")
                .icon(IconName::Clipboard)
                .checked(state.share_clipboard),
        )
        // The draft's rule: the notice is about the clipboard that is shared, so it is dimmed while none is.
        .child(
            Switch::new("settings-too-big")
                .label("Tell me when it is too big to share")
                .icon(IconName::Warn)
                .checked(state.too_big_notice)
                .disabled(!state.share_clipboard),
        )
}

#[cfg(test)]
mod tests {
    use saseon::test::{a11y_tree, open};
    use saseon::theme::{Scheme, Theme, ThemeMode};
    use saseon::{Context, Render, TestAppContext, px};

    use super::*;

    struct Page(SettingsState);

    impl Render for Page {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(1198.)).child(SettingsView::new(
                self.0.clone(),
                SettingsActions {
                    automatic_updates: Box::new(|_| {}),
                },
            ))
        }
    }

    /// The draft's own values, as the Library draws them.
    fn draft_values() -> SettingsState {
        SettingsState {
            automatic_updates: Some(true),
            update_detail: "Updates from GitHub Releases restart Burrow immediately.",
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

    fn tree_of(cx: &mut TestAppContext, state: SettingsState) -> String {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (_, mut window) = open(cx, |_, _| Page(state));
        window.run_until_parked();
        a11y_tree(&mut window)
    }

    /// The line of the tree with this role and name.
    fn line<'a>(tree: &'a str, control: &str) -> &'a str {
        tree.lines()
            .find(|line| line.trim_start().starts_with(control))
            .unwrap_or_else(|| panic!("{control} is in\n{tree}"))
    }

    #[saseon::test]
    fn the_draft_values_show_in_the_controls(cx: &mut TestAppContext) {
        let tree = tree_of(cx, draft_values());

        for (control, on) in [
            ("RadioButton \"Auto\"", true),
            ("RadioButton \"Manual\"", false),
            ("Switch \"Automatic updates\"", true),
            ("Switch \"Relative mouse movement\"", false),
            ("Switch \"Scroll Lock keeps the cursor here\"", true),
            ("Switch \"Share the clipboard\"", true),
            ("Switch \"Tell me when it is too big to share\"", true),
        ] {
            let line = line(&tree, control);
            assert_eq!(line.contains("toggled=True"), on, "{line}");
        }
        for (field, value) in [("Wait at the edge", "250"), ("Double tap within", "0")] {
            let line = line(&tree, &format!("SpinButton \"{field}\""));
            assert!(line.contains(value), "{line}");
        }
        assert!(
            tree.contains("24800\u{2013}24809"),
            "the range is in\n{tree}"
        );
    }

    #[saseon::test]
    fn with_no_settings_from_the_core_nothing_is_made_up(cx: &mut TestAppContext) {
        let tree = tree_of(cx, SettingsState::default());

        assert!(!tree.contains("toggled=True"), "{tree}");
        assert!(!tree.contains("24800"), "{tree}");
        assert!(
            tree.contains("value=\"\u{2014}\""),
            "the port is a dash in\n{tree}"
        );
    }

    #[saseon::test]
    fn a_manual_port_shows_its_number(cx: &mut TestAppContext) {
        let tree = tree_of(
            cx,
            SettingsState {
                port: PortLook::Manual(24800),
                ..SettingsState::default()
            },
        );

        assert!(line(&tree, "RadioButton \"Manual\"").contains("toggled=True"));
        assert!(line(&tree, "SpinButton \"Port number\"").contains("24800"));
        assert!(
            !tree.contains("24800\u{2013}"),
            "the range is not drawn in\n{tree}"
        );
    }

    /// Each comes with the feature it sets (`design/UI.md`, "Porting the draft").
    #[saseon::test]
    fn only_automatic_updates_can_change(cx: &mut TestAppContext) {
        let tree = tree_of(cx, draft_values());

        for control in tree.lines().filter(|line| {
            ["Switch", "RadioButton", "SpinButton"]
                .iter()
                .any(|role| line.trim_start().starts_with(role))
        }) {
            assert_eq!(
                control.contains("Click"),
                control.contains("Automatic updates"),
                "{control}"
            );
        }
    }
}
