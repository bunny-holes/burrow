//! Burrow announces three things, and nothing else: a new computer found nearby, a computer connected, a computer
//! disconnected. The cursor crossing to another computer is not one of them: it happens all the time. Neither is anything
//! the user did themselves.
//!
//! Each is said in one of two places. While the window is in front, inside it: the notice below, over the panel's top
//! right. Behind other windows, minimised or closed to the tray, the operating system says it in its own banner, on
//! macOS, Windows and Linux alike. Burrow gives that banner content only, the computer's name and one line, and the OS
//! draws it.
use gpui::{div, prelude::*, px};

use crate::components::{display, icon, micro};
use crate::draw::{Cut, RingKind, plate, ring};
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Found,
    Connected,
    Disconnected,
}

impl Kind {
    fn ring(self) -> RingKind {
        match self {
            Kind::Found => RingKind::New,
            Kind::Connected => RingKind::Live,
            Kind::Disconnected => RingKind::Offline,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Kind::Found => "found nearby · on the shelf",
            Kind::Connected => "connected",
            Kind::Disconnected => "disconnected",
        }
    }

    /// The one line under the computer's name in the OS banner.
    fn line(self) -> &'static str {
        match self {
            Kind::Found => "Found nearby, waiting on the shelf.",
            Kind::Connected => "Connected.",
            Kind::Disconnected => "Disconnected.",
        }
    }

    /// What a screen reader says for the notice, including where pressing it goes.
    pub fn say(self, name: &str) -> String {
        match self {
            Kind::Found => format!("{name} found nearby. Show the shelf"),
            Kind::Connected => format!("{name} connected. Show it on the desk"),
            Kind::Disconnected => format!("{name} disconnected. Show it on the desk"),
        }
    }
}

/// The notice's face. `group` names the button it sits in, so the plate lightens under the pointer. Only a new
/// computer has somewhere to go, the shelf, so only it carries the arrow.
pub fn body(t: Theme, kind: Kind, name: &str, group: Option<&'static str>) -> gpui::Div {
    div().size_full().child(
        div()
            .size_full()
            .relative()
            .flex()
            .items_center()
            .gap(px(12.))
            .pl(px(10.))
            .pr(px(16.))
            .text_color(t.onplate)
            .child(plate(Cut::br(9.), Some(t.plate), None))
            .when_some(group, |d, g| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .opacity(0.)
                        .group_hover(g, |s| s.opacity(1.))
                        .child(plate(Cut::br(9.), Some(t.hover(t.plate)), None)),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_none()
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(t.accent)
                    .child(ring(kind.ring(), 22., t.onaccent, t.onaccent)),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(display(17., name.to_string()))
                    .child(micro(t, kind.label()).text_color(t.onplate.opacity(0.7))),
            )
            .when(kind == Kind::Found, |d| {
                d.child(
                    div()
                        .relative()
                        .ml_auto()
                        .child(icon("arrow-up", 18., t.onplate)),
                )
            }),
    )
}

/// The OS banner: content only. The title is the computer's name and the body one line; the OS adds the app's name
/// and icon and draws the rest. The shipped app posts it through UNUserNotificationCenter on macOS, a text-only toast
/// on Windows and org.freedesktop.Notifications on Linux; pressing it brings the window up where the notice would have
/// gone. This prototype is not an app bundle, which macOS requires for that, so it borrows osascript, and the banner
/// shows Script Editor's icon.
pub fn os(kind: Kind, name: &str) {
    #[cfg(target_os = "macos")]
    {
        let name = name.replace(['"', '\\'], "");
        let script = format!(
            "display notification \"{}\" with title \"{name}\"",
            kind.line()
        );
        let _ = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .spawn();
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (kind, name);
}
