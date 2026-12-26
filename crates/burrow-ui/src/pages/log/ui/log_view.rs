//! The log page's view.

use saseon::a11y::static_text;
use saseon::button::Button;
use saseon::component::Size;
use saseon::group_box::{GroupBox, GroupBoxVariants as _};
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::{Theme, Tone};
use saseon::{
    ActiveTheme as _, App, Disableable as _, Icon, IconName, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, Sizable as _,
    StatefulInteractiveElement as _, Styled as _, StyledExt as _, ThemeStyled as _, Window, div,
};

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
    /// What a screen reader hears after the time.
    fn word(self) -> &'static str {
        match self {
            LogLevel::Info => "info",
            LogLevel::Warn => "warn",
        }
    }

    fn mark(self) -> (IconName, Tone) {
        match self {
            LogLevel::Info => (IconName::Info, Tone::Muted),
            LogLevel::Warn => (IconName::Warn, Tone::Warning),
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

/// How many lines there are and how many warn, a copy button, and the lines. Copy is drawn only: it comes with a core that
/// keeps a log.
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
        let theme = *cx.theme();
        let lines = self.state.lines;
        let warnings = lines
            .iter()
            .filter(|line| line.level == LogLevel::Warn)
            .count();
        let warned = if warnings > 0 {
            Tone::Warning
        } else {
            Tone::Muted
        };
        let head = div()
            .flex()
            .items_center()
            .gap_by(Space::Margin)
            .child(count(
                "log-count",
                format!("{} lines", lines.len()),
                IconName::Log,
                Tone::Muted,
                &theme,
            ))
            .child(count(
                "log-warnings",
                format!("{warnings} warnings"),
                IconName::Warn,
                warned,
                &theme,
            ))
            .child(
                div().ml_auto().child(
                    Button::icon_only("log-copy", IconName::Copy, "Copy log")
                        .with_size(Size::Small)
                        .disabled(true),
                ),
            );
        let list = div()
            .id("log-lines")
            .role(Role::List)
            .aria_label("Log")
            .v_flex()
            .overflow_x_scroll()
            .children(
                lines
                    .into_iter()
                    .enumerate()
                    .map(|(index, line)| row(index, line, &theme)),
            );
        GroupBox::new()
            .id("log")
            .outline()
            .accessibility_label("Log")
            .child(head)
            .child(list)
    }
}

/// An icon and what it counts.
fn count(
    id: &'static str,
    says: String,
    icon: IconName,
    tone: Tone,
    theme: &Theme,
) -> impl IntoElement {
    let says = SharedString::from(says);
    static_text(
        id,
        says.clone(),
        div()
            .flex()
            .items_center()
            .gap_by(Space::Tight)
            .step(Step::Mono)
            .tone(tone, theme)
            .child(Icon::new(icon).with_size(Size::Small).tone(tone, theme))
            .child(says),
    )
}

fn row(index: usize, line: LogLine, theme: &Theme) -> impl IntoElement {
    let LogLine {
        time,
        level,
        message,
    } = line;
    let (icon, tone) = level.mark();
    div()
        .id(("log-line", index))
        .debug_selector(|| "log-line".into())
        .role(Role::ListItem)
        .aria_label(format!("{time} {} {message}", level.word()))
        .flex()
        .flex_none()
        .items_center()
        .gap_by(Space::Gap)
        .pad_y(Space::Tight)
        .whitespace_nowrap()
        .step(Step::Mono)
        .child(div().flex_none().tone(Tone::Muted, theme).child(time))
        .child(Icon::new(icon).with_size(Size::Small).tone(tone, theme))
        .child(div().flex_none().child(message))
}

#[cfg(test)]
mod tests {
    use saseon::test::{a11y_tree, open};
    use saseon::theme::{Scheme, ThemeMode};
    use saseon::{Context, Render, TestAppContext, px};

    use super::*;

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

    fn tree_of(cx: &mut TestAppContext, state: LogState) -> String {
        cx.update(|cx| cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light)));
        let (_, mut window) = open(cx, |_, _| Page(state));
        window.run_until_parked();
        a11y_tree(&mut window)
    }

    #[saseon::test]
    fn the_draft_lines_show_with_their_level_and_the_counts(cx: &mut TestAppContext) {
        let tree = tree_of(cx, draft_lines());

        assert_eq!(tree.matches("ListItem").count(), 9, "{tree}");
        for said in [
            "ListItem \"10:02:11 warn port 24800 is in use by another program, trying 24801\"",
            "ListItem \"10:14:03 info air-13 is not in the layout, on the shelf\"",
            "value=\"9 lines\"",
            "value=\"2 warnings\"",
        ] {
            assert!(tree.contains(said), "{said} in\n{tree}");
        }
    }

    #[saseon::test]
    fn with_no_log_from_the_core_the_page_shows_no_lines(cx: &mut TestAppContext) {
        let tree = tree_of(cx, LogState::default());

        assert_eq!(tree.matches("ListItem").count(), 0, "{tree}");
        assert!(tree.contains("value=\"0 lines\""), "{tree}");
        assert!(tree.contains("value=\"0 warnings\""), "{tree}");
    }

    #[saseon::test]
    fn copy_is_drawn_only(cx: &mut TestAppContext) {
        let tree = tree_of(cx, draft_lines());

        let copy = tree
            .lines()
            .find(|line| line.contains("Button \"Copy log\""))
            .unwrap_or_else(|| panic!("the page has Copy:\n{tree}"));
        assert!(!copy.contains("Click"), "{copy}");
    }
}
