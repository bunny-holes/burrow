//! The log page's view.

use saseon::IconName;
use saseon::a11y::disabled;
use saseon::draw::{Cut, plate};
use saseon::theme::{MONO, Theme};
use saseon::{
    App, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, svg,
};

use crate::shared::theme::accent_text;

/// How much a line of the log matters: the draft's two levels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(
    not(debug_assertions),
    expect(
        dead_code,
        reason = "the core keeps no log yet, so only the Library draws lines"
    )
)]
pub(crate) enum LogLevel {
    Info,
    Warn,
}

impl LogLevel {
    /// The draft's screen-reader-only word after the time.
    fn word(self) -> &'static str {
        match self {
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
        }
    }
}

/// One line of the log as the page shows it: the time, already written for people, and what happened.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct LogLine {
    pub(crate) time: SharedString,
    pub(crate) level: LogLevel,
    pub(crate) message: SharedString,
}

/// What the log page shows. The default is what the app shows while the core keeps no log for it: no lines.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct LogState {
    pub(crate) lines: Vec<LogLine>,
}

/// The size of the draft's log text, in the header and in the lines.
const TEXT_SIZE: f32 = 13.;
const HEAD_ICON: f32 = 16.;
const LINE_ICON: f32 = 15.;
const COPY_SIZE: f32 = 36.;
const COPY_ICON: f32 = 18.;

/// The draft's log: a box with a head (how many lines, how many warnings, a copy button) over the lines. Copy is
/// drawn only: it comes with a core that keeps a log.
#[derive(IntoElement)]
pub(crate) struct LogView {
    state: LogState,
}

impl LogView {
    pub(crate) fn new(state: LogState) -> Self {
        Self { state }
    }
}

impl RenderOnce for LogView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let lines = self.state.lines;
        let warnings = lines
            .iter()
            .filter(|line| line.level == LogLevel::Warn)
            .count();
        div()
            .debug_selector(|| "log".into())
            .relative()
            .w_full()
            .flex()
            .flex_col()
            // The plate draws its line without taking room, so the box keeps 1px for it.
            .p(px(1.))
            .child(plate(
                Cut::top_right(16.),
                Some(theme.panel()),
                Some(theme.ink()),
            ))
            .child(head(lines.len(), warnings, &theme))
            .child(list(&lines, &theme))
    }
}

fn head(lines: usize, warnings: usize, theme: &Theme) -> impl IntoElement {
    let warning_color = if warnings > 0 {
        accent_text(theme)
    } else {
        theme.muted()
    };
    div()
        .flex()
        .items_center()
        .gap(px(20.))
        .py(px(8.))
        .pr(px(8.))
        .pl(px(16.))
        .border_b_1()
        .border_color(theme.hair())
        .font_family(MONO)
        .text_size(px(TEXT_SIZE))
        .font_weight(FontWeight::NORMAL)
        .line_height(px(TEXT_SIZE * 1.5))
        .text_color(theme.ink())
        .child(count(
            "log-count",
            format!("{lines} lines"),
            IconName::Log,
            (theme.muted(), theme.ink()),
            lines,
        ))
        .child(count(
            "log-warnings",
            format!("{warnings} warnings"),
            IconName::Warn,
            (warning_color, warning_color),
            warnings,
        ))
        .child(copy_button(theme))
}

/// An icon and a number. A screen reader hears the draft's hidden word after the number.
fn count(
    id: &'static str,
    name: String,
    icon: IconName,
    (icon_color, number_color): (Hsla, Hsla),
    number: usize,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(name)
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            svg()
                .path(icon.path())
                .size(px(HEAD_ICON))
                .flex_none()
                .text_color(icon_color),
        )
        .child(div().text_color(number_color).child(number.to_string()))
}

fn copy_button(theme: &Theme) -> impl IntoElement {
    disabled(
        div()
            .id("log-copy")
            .role(Role::Button)
            .aria_label("Copy log")
            .relative()
            .ml_auto()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(COPY_SIZE))
            .child(plate(
                Cut::top_right(9.),
                Some(theme.panel()),
                Some(theme.ink()),
            ))
            .child(
                svg()
                    .path(IconName::Copy.path())
                    .size(px(COPY_ICON))
                    .flex_none()
                    .text_color(theme.ink()),
            ),
    )
}

fn list(lines: &[LogLine], theme: &Theme) -> impl IntoElement {
    div()
        .id("log-lines")
        .role(Role::List)
        .flex()
        .flex_col()
        .overflow_x_scroll()
        .py(px(8.))
        .font_family(MONO)
        .text_size(px(TEXT_SIZE))
        .font_weight(FontWeight::NORMAL)
        .line_height(px(TEXT_SIZE * 2.))
        .text_color(theme.ink())
        .children(
            lines
                .iter()
                .enumerate()
                .map(|(index, line)| row(index, line, theme)),
        )
}

fn row(index: usize, line: &LogLine, theme: &Theme) -> impl IntoElement {
    let warn = line.level == LogLevel::Warn;
    let (icon, icon_color) = if warn {
        (IconName::Warn, theme.accent())
    } else {
        (IconName::Info, theme.hair())
    };
    div()
        .id(("log-line", index))
        .debug_selector(|| "log-line".into())
        .role(Role::ListItem)
        .aria_label(format!(
            "{} {} {}",
            line.time,
            line.level.word(),
            line.message
        ))
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .px(px(16.))
        .whitespace_nowrap()
        .when(warn, |row| {
            row.child(
                div()
                    .debug_selector(|| "log-warn-bar".into())
                    .absolute()
                    .top(px(6.))
                    .bottom(px(6.))
                    .left_0()
                    .w(px(3.))
                    .bg(theme.accent()),
            )
        })
        .child(
            div()
                .flex_none()
                .text_color(theme.muted())
                .child(line.time.clone()),
        )
        .child(
            svg()
                .path(icon.path())
                .size(px(LINE_ICON))
                .flex_none()
                .text_color(icon_color),
        )
        .child(div().flex_none().child(line.message.clone()))
}

#[cfg(test)]
mod tests {
    use saseon::{Context, Element as _, Render, TestAppContext, VisualTestContext, point};
    use serde_json::Value;

    use super::*;
    use saseon::theme::{Scheme, ThemeMode};

    struct Page(LogState);

    impl Render for Page {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(1198.)).child(LogView::new(self.0.clone()))
        }
    }

    fn line(time: &'static str, level: LogLevel, message: &'static str) -> LogLine {
        LogLine {
            time: time.into(),
            level,
            message: message.into(),
        }
    }

    /// The draft's nine lines, as the Library draws them.
    fn draft_lines() -> LogState {
        LogState {
            lines: vec![
                line(
                    "10:02:11",
                    LogLevel::Warn,
                    "port 24800 is in use by another program, trying 24801",
                ),
                line(
                    "10:02:11",
                    LogLevel::Info,
                    "listening on [::]:24801 and 0.0.0.0:24801",
                ),
                line(
                    "10:02:11",
                    LogLevel::Info,
                    "mdns: advertising this computer as studio-mac on port 24801",
                ),
                line(
                    "10:02:12",
                    LogLevel::Info,
                    "mdns: found desk-pc at 192.168.0.21, trusted",
                ),
                line(
                    "10:02:12",
                    LogLevel::Info,
                    "desk-pc: connected, tls 1.3, X25519MLKEM768",
                ),
                line(
                    "10:02:12",
                    LogLevel::Info,
                    "desk-pc: handshake, layout rev 14 on both, studio-mac in control",
                ),
                line(
                    "10:05:40",
                    LogLevel::Warn,
                    "\"thinkpad\" did not answer for 30 s, marked offline",
                ),
                line(
                    "10:14:03",
                    LogLevel::Info,
                    "mdns: found air-13 at 192.168.0.40",
                ),
                line(
                    "10:14:03",
                    LogLevel::Info,
                    "air-13 is not in the layout, on the shelf",
                ),
            ],
        }
    }

    /// The tree of the page in a window, as GPUI dumps it for a screen reader's first look.
    fn nodes_of(cx: &mut TestAppContext, state: LogState) -> Vec<Value> {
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

    fn with_role<'a>(nodes: &'a [Value], role: &'a str) -> impl Iterator<Item = &'a Value> {
        nodes
            .iter()
            .filter(move |node| node["aria"]["role"] == role)
    }

    fn has_group(nodes: &[Value], label: &str) -> bool {
        with_role(nodes, "Group").any(|node| node["aria"]["label"] == label)
    }

    /// Where a part is drawn when the view stands alone in a window.
    fn bounds_of(
        cx: &mut TestAppContext,
        state: LogState,
        selector: &'static str,
    ) -> Option<saseon::Bounds<saseon::Pixels>> {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (_page, window) = cx.add_window_view(|_, _| Page(state));
        let mut window: VisualTestContext = window.clone();
        window.run_until_parked();
        window.debug_bounds(selector)
    }

    #[saseon::test]
    fn the_draft_lines_show_with_their_level_and_the_counts(cx: &mut TestAppContext) {
        let nodes = nodes_of(cx, draft_lines());

        let items: Vec<&Value> = with_role(&nodes, "ListItem").collect();
        assert_eq!(items.len(), 9);
        let names: Vec<String> = with_role(&nodes, "ListItem")
            .filter_map(|node| node["aria"]["label"].as_str().map(str::to_owned))
            .collect();
        assert!(
            names.contains(
                &"10:02:11 warn port 24800 is in use by another program, trying 24801".to_owned()
            ),
            "the first line is named by its time, level and message: {names:?}"
        );
        assert!(
            names.contains(&"10:14:03 info air-13 is not in the layout, on the shelf".to_owned())
        );
        assert!(has_group(&nodes, "9 lines"));
        assert!(has_group(&nodes, "2 warnings"));
        assert_eq!(with_role(&nodes, "List").count(), 1);
    }

    #[saseon::test]
    fn with_no_log_from_the_core_the_page_shows_no_lines(cx: &mut TestAppContext) {
        let nodes = nodes_of(cx, LogState::default());

        assert_eq!(with_role(&nodes, "ListItem").count(), 0);
        assert!(has_group(&nodes, "0 lines"));
        assert!(has_group(&nodes, "0 warnings"));
    }

    #[test]
    fn copy_is_drawn_only() {
        let mut node = accesskit::Node::new(Role::Button);
        copy_button(&Theme::new(&Scheme::SASEON, ThemeMode::Light))
            .into_element()
            .write_a11y_info(&mut node);

        assert!(node.is_disabled());
        assert_eq!(node.label(), Some("Copy log"));
    }

    #[saseon::test]
    fn a_warning_line_has_the_accent_bar(cx: &mut TestAppContext) {
        let state = LogState {
            lines: vec![line("10:05:40", LogLevel::Warn, "thinkpad is offline")],
        };
        let line_at = bounds_of(cx, state.clone(), "log-line").expect("the line is drawn");
        let bar = bounds_of(cx, state, "log-warn-bar").expect("a warning has a bar");

        assert_eq!(bar.size.width, px(3.));
        assert_eq!(bar.size.height, px(14.));
        assert_eq!(bar.origin, line_at.origin + point(px(0.), px(6.)));
    }

    #[saseon::test]
    fn an_info_line_has_no_bar(cx: &mut TestAppContext) {
        let state = LogState {
            lines: vec![line("10:14:03", LogLevel::Info, "air-13 is on the shelf")],
        };

        assert!(bounds_of(cx, state.clone(), "log-line").is_some());
        assert_eq!(bounds_of(cx, state, "log-warn-bar"), None);
    }
}
