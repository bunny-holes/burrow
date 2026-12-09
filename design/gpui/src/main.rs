//! Burrow components in GPUI: one sheet with every building block of the web draft, to judge the quality side by side.
//! Run with `cargo run` (follows the system appearance) or `cargo run -- --dark` / `--light`. Press T to flip.
mod assets;
mod chrome;
mod components;
mod debug;
mod draw;
mod notice;
mod theme;
mod tray;

use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt, App, Bounds, ClickEvent, Context, CursorStyle, DragMoveEvent,
    FontWeight, KeyBinding, KeyDownEvent, Menu, MenuItem, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, Window, WindowAppearance,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, actions, canvas, div, point, prelude::*,
    px, size,
};

use components::*;
use draw::{Cut, RingKind, arc, circle, grid_lines, plate};
use theme::{MONO, Theme};

/// The window's outline: the top-right and bottom-left corners cut, as in the web draft. The window is this shape.
const FRAME: Cut = Cut {
    tl: 0.,
    tr: 30.,
    br: 0.,
    bl: 30.,
};

const HOLD: Duration = Duration::from_millis(800);

pub struct Gallery {
    focus: gpui::FocusHandle,
    dark: Option<bool>,
    running: bool,
    hold: Option<Instant>,
    over_power: bool,
    mouse: Point<Pixels>,
    relative: bool,
    lock: bool,
    clip: bool,
    port_auto: bool,
    tab: usize,
    selected: &'static str,
    machines: Vec<Comp>,
    shelf: Vec<ShelfItem>,
    dragging: Option<Dragged>,
    hover_cell: Option<(usize, usize)>,
    toast: Option<(&'static str, Vec<String>)>,
    toast_gen: u64,
    /// A computer found while the window is in view, said inside it (see notice.rs).
    /// What it says, about which computer: (kind, id, name).
    notice: Option<(notice::Kind, &'static str, &'static str)>,
    notice_gen: u64,
    modal: Option<&'static str>,
    debug: Option<WindowHandle<debug::DebugView>>,
    /// The computer in control: the one whose own mouse and keyboard are in use.
    lead: &'static str,
}

const COLS: usize = 5;
const ROWS: usize = 3;
const CW: f32 = 200.;
const CH: f32 = 130.;

actions!(
    burrow,
    [
        Quit,
        ToggleRunning,
        ToggleTheme,
        OpenDebug,
        SimulateFound,
        SimulateLink,
        PassControl
    ]
);

#[derive(Clone)]
struct Comp {
    id: &'static str,
    name: &'static str,
    os: &'static str,
    kind: CardKind,
    col: usize,
    row: usize,
}

#[derive(Clone)]
struct ShelfItem {
    id: &'static str,
    name: &'static str,
    os: &'static str,
    state: Found,
}

/// What travels with the pointer while a card is dragged; it also draws the card under the pointer.
#[derive(Clone)]
struct Dragged {
    id: &'static str,
    name: &'static str,
    os: &'static str,
    kind: CardKind,
    from_shelf: bool,
    t: Theme,
}

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().opacity(0.85).child(card(
            self.t,
            self.kind,
            self.name,
            self.os,
            false,
            false,
            self.t.panel2,
        ))
    }
}

impl Gallery {
    fn theme(&self, window: &Window) -> Theme {
        let dark = self.dark.unwrap_or(matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ));
        if dark { Theme::dark() } else { Theme::light() }
    }

    fn lead_name(&self) -> &'static str {
        self.machines
            .iter()
            .find(|m| m.id == self.lead)
            .map(|m| m.name)
            .unwrap_or("—")
    }

    fn section(&self, t: Theme, title: &str) -> gpui::Div {
        div().flex().flex_col().gap(px(12.)).child(micro(t, title))
    }

    fn toolbar(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let live = self.running;
        let meta = [
            ("link", if live { "1/2" } else { "0/2" }, 3.),
            // In control: whose own mouse and keyboard are in use. Any computer can be; nobody is the server.
            ("cursor", if live { self.lead_name() } else { "—" }, 10.),
            ("pulse", if live { "2 ms" } else { "—" }, 5.),
            ("port", "24801", 5.),
            ("lock", "ML-KEM", 6.),
        ];
        let progress = self
            .hold
            .map(|h| h.elapsed().as_secs_f32() / HOLD.as_secs_f32())
            .unwrap_or(0.);
        let power = button(
            "power",
            t,
            if live {
                Variant::Primary
            } else {
                Variant::Line
            },
            48.,
            Cut::NONE,
            false,
        )
        .cursor(CursorStyle::Crosshair)
        .aria_label(if live {
            "Stop sharing (hold)"
        } else {
            "Start sharing (hold)"
        })
        .child(icon(
            if live { "power" } else { "off" },
            22.,
            if live {
                t.onaccent
            } else if self.hold.is_some() {
                t.accent
            } else {
                t.muted
            },
        ))
        .when(self.hold.is_some() && live, |d| {
            d.child(div().absolute().size_full())
        })
        .on_hover(cx.listener(|this, over: &bool, _, cx| {
            this.over_power = *over;
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                this.hold = Some(Instant::now());
                cx.notify();
            }),
        );
        let _ = progress;
        let tab = self.tab.min(3);
        panel(t, FRAME, t.ink)
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .h(px(40.))
                    .gap(px(16.))
                    .pl(px(20.))
                    .border_b_1()
                    .border_color(t.hair)
                    .child(div().flex().gap(px(8.)).children((0..3).map(|i| {
                        // The window's own controls: close, minimise, zoom. The window has no system frame, so these are real.
                        let label = ["Close", "Minimize", "Zoom"][i];
                        div()
                            .id(("light", i))
                            .role(gpui::Role::Button)
                            .aria_label(label)
                            .size(px(14.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .border_1()
                            .border_color(t.ink)
                            .cursor_pointer()
                            .hover(move |s| s.bg(t.panel2))
                            .when(i == 0, |d| {
                                d.child(div().size(px(5.)).rounded_full().bg(t.accent))
                            })
                            .on_click(move |_: &ClickEvent, window, cx| match i {
                                0 => cx.quit(),
                                1 => window.minimize_window(),
                                _ => window.zoom_window(),
                            })
                    })))
                    // The rest of the title bar is the handle: dragging here moves the window.
                    .child(
                        div()
                            .id("titlebar")
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.start_window_move()
                            })
                            .child(div().size(px(20.)).bg(t.accent))
                            .child(micro(t, "Burrow").text_color(t.ink)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .px(px(20.))
                    .py(px(16.))
                    .gap(px(28.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(icon(
                                ["layout", "settings", "log", "library"][tab],
                                28.,
                                t.ink,
                            ))
                            .child(
                                display(26., ["Desk", "Settings", "Log", "Library"][tab])
                                    .text_color(t.ink),
                            ),
                    )
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .font_family(MONO)
                            .text_size(px(13.))
                            .text_color(if live { t.ink } else { t.muted })
                            .children(meta.into_iter().map(|(name, value, chars)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_end()
                                    .gap(px(6.))
                                    .w(px(chars * 7.8 + 22.))
                                    .child(icon(name, 16., t.muted))
                                    .child(value)
                            }))
                            .child(power),
                    ),
            )
            .child(self.body(t, cx))
            .child(self.footer(t, cx))
    }

    /// Under the toolbar: the rail and the panel of the chosen tab. Every panel shares one place, sized by the
    /// tallest (the desk), so switching tabs never changes the window.
    fn body(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = self.tab;
        let desk = div()
            .flex()
            .items_start()
            .gap(px(24.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .child(self.board(t, cx))
                    .child(self.shelf(t, cx)),
            )
            .child(self.inspector(t, cx));
        let other = match tab {
            1 => Some(self.settings(t, cx).into_any_element()),
            2 => Some(self.log_view(t, cx).into_any_element()),
            3 => Some(self.library(t, cx).into_any_element()),
            _ => None,
        };
        // A computer found while the window is in view is said here, over the panel's top right, for 4 s. It floats,
        // so nothing under it moves; pressing it shows the shelf where the computer waits.
        let notice_gen = self.notice_gen;
        let notice = self.notice.map(|(kind, id, name)| {
            let el = div().absolute().top(px(16.)).right(px(24.)).child(
                div()
                    .id("notice")
                    .occlude()
                    .w(px(340.))
                    .h(px(64.))
                    .cursor_pointer()
                    .group("notice")
                    .role(gpui::Role::Button)
                    .aria_label(kind.say(name))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        // Pressing it shows where the computer is: the shelf for a new one, its card otherwise.
                        this.tab = 0;
                        if kind != notice::Kind::Found {
                            this.selected = id;
                        }
                        this.notice = None;
                        cx.notify();
                    }))
                    .child(notice::body(t, kind, name, Some("notice"))),
            );
            // It slides in from the right. The --notice flag shows it before the window is in front, and GPUI draws no
            // animation frames for a window in the back, so that one stands still.
            if notice_gen == 0 {
                el.into_any_element()
            } else {
                el.with_animation(
                    ("notice", notice_gen as usize),
                    Animation::new(Duration::from_millis(180)),
                    |el, k| el.opacity(k).right(px(24. - 16. * (1. - k))),
                )
                .into_any_element()
            }
        });
        div()
            .relative()
            .flex()
            .flex_1()
            .border_t_1()
            .border_color(t.hair)
            .child(self.rail(t, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .p(px(24.))
                    .child(div().when(tab != 0, |d| d.invisible()).child(desk))
                    .when_some(other, |d, o| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                                .p(px(24.))
                                .child(o),
                        )
                    })
                    .children(notice),
            )
    }

    /// Not part of the app: every part on one scrolling page, inside the real window, to judge them where they live.
    fn library(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div().id("library").size_full().overflow_y_scroll().child(
            div()
                .flex()
                .flex_col()
                .gap(px(28.))
                .pb(px(24.))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(48.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(28.))
                                .w(px(600.))
                                .child(self.buttons(t, cx))
                                .child(self.rings(t))
                                .child(self.icons(t)),
                        )
                        .child(self.toasts(t)),
                )
                .child(self.overlays(t, cx)),
        )
    }

    /// The bottom line: the debug window's switch and the draft number.
    fn footer(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .flex()
            .items_center()
            .h(px(36.))
            .pl(px(40.))
            .pr(px(24.))
            .border_t_1()
            .border_color(t.hair)
            .child(
                button("footer-debug", t, Variant::Ghost, 28., Cut::NONE, false)
                    .aria_label("Debug window")
                    .child(icon(
                        "pulse",
                        16.,
                        if self.debug.is_some() {
                            t.accent
                        } else {
                            t.muted
                        },
                    ))
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| this.open_debug(window, cx)),
                    ),
            )
            .child(div().ml_auto().child(micro(t, "Draft 04")))
    }

    /// The log, the same on every computer: it listens, finds the others, and agrees on the layout and on who is in
    /// control when they connect.
    fn log_view(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let lead = self.lead_name();
        let lines: Vec<(&str, bool, String)> = vec![
            (
                "10:02:11",
                true,
                "port 24800 is in use by another program, trying 24801".into(),
            ),
            (
                "10:02:11",
                false,
                "listening on [::]:24801 and 0.0.0.0:24801".into(),
            ),
            (
                "10:02:11",
                false,
                "mdns: advertising this computer as studio-mac on port 24801".into(),
            ),
            (
                "10:02:12",
                false,
                "mdns: found desk-pc at 192.168.0.21, trusted".into(),
            ),
            (
                "10:02:12",
                false,
                "desk-pc: connected, tls 1.3, X25519MLKEM768".into(),
            ),
            (
                "10:02:12",
                false,
                format!("desk-pc: handshake, layout rev 14 on both, {lead} in control"),
            ),
            (
                "10:05:40",
                true,
                "\"thinkpad\" did not answer for 30 s, marked offline".into(),
            ),
            (
                "10:14:03",
                false,
                "mdns: found air-13 at 192.168.0.40".into(),
            ),
            (
                "10:14:03",
                false,
                "air-13 is not in the layout, on the shelf".into(),
            ),
        ];
        let warns = lines.iter().filter(|l| l.1).count();
        let text = lines
            .iter()
            .map(|(time, _, msg)| format!("{time}  {msg}"))
            .collect::<Vec<_>>()
            .join("\n");
        panel(t, Cut::tr(16.), t.ink)
            .flex()
            .flex_col()
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .py(px(8.))
                    .pl(px(16.))
                    .pr(px(8.))
                    .border_b_1()
                    .border_color(t.hair)
                    .font_family(MONO)
                    .text_size(px(13.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon("log", 16., t.muted))
                            .child(lines.len().to_string()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_color(if warns > 0 { t.accent } else { t.muted })
                            .child(icon(
                                "warn",
                                16.,
                                if warns > 0 { t.accent } else { t.muted },
                            ))
                            .child(warns.to_string()),
                    )
                    .child(
                        div().ml_auto().child(
                            button("log-copy", t, Variant::Line, 36., Cut::tr(9.), false)
                                .aria_label("Copy log")
                                .child(icon("copy", 18., t.ink))
                                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        text.clone(),
                                    ))
                                })),
                        ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .py(px(8.))
                    .children(lines.into_iter().map(|(time, warn, msg)| {
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .h(px(26.))
                            .px(px(16.))
                            .font_family(MONO)
                            .text_size(px(13.))
                            .text_color(t.ink)
                            .when(warn, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .left_0()
                                        .top(px(6.))
                                        .bottom(px(6.))
                                        .w(px(3.))
                                        .bg(t.accent),
                                )
                            })
                            .child(div().text_color(t.muted).child(time))
                            .child(icon(
                                if warn { "warn" } else { "info" },
                                15.,
                                if warn { t.accent } else { t.hair },
                            ))
                            .child(msg)
                    })),
            )
    }

    fn buttons(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let tip = move |text: &'static str| {
            move |_: &mut Window, cx: &mut App| {
                cx.new(|_| TipView {
                    t,
                    text: text.into(),
                })
                .into()
            }
        };
        self.section(t, "Buttons")
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        button("connect", t, Variant::Line, 38., Cut::NONE, false)
                            .child(icon("arrow", 20., t.ink))
                            .tooltip(tip("Connect")),
                    )
                    .child(
                        button("save", t, Variant::Primary, 44., Cut::br(9.), false)
                            .child(icon("check", 22., t.onaccent).into_any_element())
                            .tooltip(tip("Save")),
                    )
                    .child(
                        button("revert", t, Variant::Ghost, 44., Cut::NONE, false)
                            .child(icon("undo", 20., t.ink))
                            .tooltip(tip("Revert")),
                    )
                    .child(
                        button("off", t, Variant::Line, 44., Cut::NONE, true)
                            .child(icon("copy", 20., t.ink)),
                    )
                    .child(
                        button("trash", t, Variant::Line, 44., Cut::br(9.), false)
                            .child(icon("trash", 20., t.ink))
                            .tooltip(tip("Remove")),
                    )
                    .child(
                        icon_toggle("clip", t, self.clip, "clipboard")
                            .tooltip(tip("Share clipboard"))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.clip = !this.clip;
                                cx.notify();
                            })),
                    )
                    .child(tip_plate(t, "Hold to stop")),
            )
            // The same controls, painted in their hover colours, so the step can be judged without a pointer.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .w(px(38.))
                            .child(mono(12., "hover").text_color(t.muted)),
                    )
                    .child(
                        div()
                            .relative()
                            .size(px(44.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(draw::plate(
                                Cut::br(9.),
                                Some(t.hover(t.accent)),
                                Some(t.hover(t.accent)),
                            ))
                            .child(icon("check", 22., t.onaccent)),
                    )
                    .child(
                        div()
                            .relative()
                            .size(px(44.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(draw::plate(Cut::br(9.), Some(t.panel2), Some(t.ink)))
                            .child(icon("trash", 20., t.ink)),
                    )
                    .child(
                        div()
                            .size(px(44.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(t.hover(t.plate))
                            .child(icon("clipboard", 20., t.onplate)),
                    )
                    .child(
                        div()
                            .size(px(44.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(t.ink)
                            .bg(t.panel2)
                            .child(icon("clipboard", 20., t.ink)),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(42.))
                            .h(px(22.))
                            .border_1()
                            .border_color(t.ink)
                            .bg(t.hover(t.accent))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(4.))
                                    .left(px(25.))
                                    .size(px(12.))
                                    .bg(t.onaccent),
                            ),
                    ),
            )
    }

    fn rings(&self, t: Theme) -> impl IntoElement {
        let kinds = [
            (RingKind::This, "this"),
            (RingKind::Live, "live"),
            (RingKind::Offline, "offline"),
            (RingKind::New, "new"),
            (RingKind::Empty, "empty"),
        ];
        let hold_sample = canvas(
            |_, _, _| (),
            move |b, _, w, _| paint_hold_cursor(w, b.center(), t, Some(0.6)),
        )
        .size(px(48.));
        self.section(t, "Rings · hold cursor at 60%").child(
            div()
                .flex()
                .items_center()
                .gap(px(20.))
                .children(kinds.into_iter().map(|(k, label)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(ring_el(t, k, 24.))
                        .child(mono(13., label).text_color(t.muted))
                }))
                .child(hold_sample),
        )
    }

    fn icons(&self, t: Theme) -> impl IntoElement {
        let names = [
            "layout",
            "server",
            "nearby",
            "settings",
            "log",
            "lock",
            "power",
            "off",
            "clipboard",
            "keycap",
            "trash",
            "crosshair",
            "check",
            "close",
            "copy",
            "shield",
            "ask",
            "eye",
            "tag",
            "wall",
            "mac",
            "windows",
            "warn",
            "info",
            "link",
            "undo",
            "arrow",
            "port",
            "cursor",
            "pulse",
            "join",
        ];
        self.section(t, "Icons · 22px, 1.25 stroke").child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(14.))
                .children(names.into_iter().map(|n| icon(n, 22., t.ink))),
        )
    }

    fn settings(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let option = |id: &'static str,
                      name: &'static str,
                      title: &'static str,
                      on: bool,
                      cx: &mut Context<Self>,
                      flip: fn(&mut Gallery)| {
            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(icon(name, 20., if on { t.ink } else { t.muted }))
                .child(
                    sans(15., FontWeight::MEDIUM, title)
                        .flex_1()
                        .text_color(t.ink),
                )
                .child(toggle(id, t, on).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        flip(this);
                        cx.notify();
                    },
                )))
        };
        let auto = self.port_auto;
        panel(t, Cut::tr(14.), t.hair)
            .w(px(420.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .children(marks(t, &["tl", "br", "bl"]))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(icon("port", 22., t.ink))
                    .child(display(18., "Network").text_color(t.ink)),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div().flex().items_center().child(micro(t, "Port")).child(
                            div()
                                .ml_auto()
                                .flex()
                                .border_1()
                                .border_color(t.ink)
                                .child(seg_button("auto", t, "Auto", auto).on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        this.port_auto = true;
                                        cx.notify();
                                    },
                                )))
                                .child(seg_button("manual", t, "Manual", !auto).on_click(
                                    cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.port_auto = false;
                                        cx.notify();
                                    }),
                                )),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(38.))
                            .px(px(12.))
                            .border_1()
                            .when(auto, |d| {
                                d.border_color(t.faint)
                                    .text_color(t.muted)
                                    .child(icon("port", 16., t.muted))
                                    .child(mono(14., "24800–24809"))
                            })
                            .when(!auto, |d| {
                                d.border_color(t.ink)
                                    .text_color(t.ink)
                                    .child(mono(15., "24800"))
                                    .child(div().ml_auto().child(micro(t, "TCP")))
                            }),
                    ),
            )
            .child(option(
                "rel",
                "cursor",
                "Relative mouse movement",
                self.relative,
                cx,
                |g| g.relative = !g.relative,
            ))
            .child(option(
                "lock",
                "keycap",
                "Scroll Lock keeps the cursor here",
                self.lock,
                cx,
                |g| g.lock = !g.lock,
            ))
    }

    fn cell_name(c: usize, r: usize) -> String {
        format!("{}{}", (b'A' + c as u8) as char, r + 1)
    }

    fn show_toast(&mut self, icon: &'static str, parts: Vec<String>, cx: &mut Context<Self>) {
        self.toast_gen += 1;
        let generation = self.toast_gen;
        self.toast = Some((icon, parts));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2600))
                .await;
            this.update(cx, |this, cx| {
                if this.toast_gen == generation {
                    this.toast = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn drop_on(&mut self, d: &Dragged, (c, r): (usize, usize), cx: &mut Context<Self>) {
        let occupant = self.machines.iter().position(|m| m.col == c && m.row == r);
        if d.from_shelf {
            if let Some(o) = occupant {
                let who = self.machines[o].name.to_string();
                self.show_toast("close", vec![who], cx);
                return;
            }
            self.machines.push(Comp {
                id: d.id,
                name: d.name,
                os: d.os,
                kind: CardKind::Live,
                col: c,
                row: r,
            });
            if let Some(s) = self.shelf.iter_mut().find(|s| s.id == d.id) {
                s.state = Found::Placed;
            }
            self.selected = d.id;
        } else if let Some(i) = self.machines.iter().position(|m| m.id == d.id) {
            if let Some(o) = occupant {
                if o == i {
                    return;
                }
                // Dropping on a computer swaps the two.
                let (oc, or) = (self.machines[i].col, self.machines[i].row);
                self.machines[o].col = oc;
                self.machines[o].row = or;
            }
            self.machines[i].col = c;
            self.machines[i].row = r;
            self.selected = d.id;
        }
        cx.notify();
    }

    fn first_free(&self) -> Option<(usize, usize)> {
        (0..ROWS)
            .flat_map(|r| (0..COLS).map(move |c| (c, r)))
            .find(|(c, r)| !self.machines.iter().any(|m| m.col == *c && m.row == *r))
    }

    fn remove(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if let Some(i) = self.machines.iter().position(|m| m.id == id) {
            let m = self.machines.remove(i);
            match self.shelf.iter_mut().find(|s| s.id == id) {
                Some(s) => s.state = Found::New,
                None => self.shelf.push(ShelfItem {
                    id: m.id,
                    name: m.name,
                    os: m.os,
                    state: Found::New,
                }),
            }
            self.selected = self.machines.first().map(|m| m.id).unwrap_or("");
            self.show_toast("trash", vec![m.name.to_string(), "→ shelf".into()], cx);
        }
    }

    fn board(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let live = self.running;
        let dragging = cx
            .has_active_drag()
            .then(|| self.dragging.clone())
            .flatten();
        let hover = if dragging.is_some() {
            self.hover_cell
        } else {
            None
        };
        let at = |c: usize, r: usize| {
            self.machines
                .iter()
                .find(|m| m.col == c && m.row == r)
                .cloned()
        };
        let links: Vec<(Comp, Comp)> = self
            .machines
            .iter()
            .filter_map(|m| at(m.col + 1, m.row).map(|n| (m.clone(), n)))
            .collect();

        let mut board = div()
            .id("board")
            .relative()
            .w(px(COLS as f32 * CW))
            .h(px(ROWS as f32 * CH))
            .flex_none()
            .border_1()
            .border_color(t.hair)
            .bg(t.panel2)
            .child(grid_lines(COLS, ROWS, t.hair))
            .on_drag_move(cx.listener(|this, e: &DragMoveEvent<Dragged>, _, cx| {
                let (b, p) = (e.bounds, e.event.position);
                this.dragging = Some(e.drag(cx).clone());
                let cell = b.contains(&p).then(|| {
                    let c = (f32::from(p.x - b.origin.x) / CW) as usize;
                    let r = (f32::from(p.y - b.origin.y) / CH) as usize;
                    (c.min(COLS - 1), r.min(ROWS - 1))
                });
                if cell != this.hover_cell {
                    this.hover_cell = cell;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, d: &Dragged, _, cx| {
                if let Some(cell) = this.hover_cell {
                    this.drop_on(d, cell, cx);
                }
                this.hover_cell = None;
                this.dragging = None;
                cx.notify();
            }));

        // The joins between neighbours: dashed to an offline one, solid orange with a dot to a live one.
        board = board.child(
            canvas(
                |_, _, _| (),
                move |b, _, w, _| {
                    for (a, z) in &links {
                        let on = live && a.kind != CardKind::Offline && z.kind != CardKind::Offline;
                        let y = b.origin.y + px(a.row as f32 * CH + 18. + 41.);
                        let x0 = b.origin.x + px(a.col as f32 * CW + 28. + 144.);
                        let x1 = b.origin.x + px(z.col as f32 * CW + 28.);
                        let col = if on { t.accent } else { t.hair };
                        let mut pb = PathBuilder::stroke(px(1.));
                        if !on {
                            pb = pb.dash_array(&[px(3.), px(3.)]);
                        }
                        pb.move_to(point(x0, y));
                        pb.line_to(point(x1, y));
                        if let Ok(p) = pb.build() {
                            w.paint_path(p, col);
                        }
                        let c = point((x0 + x1) / 2., y);
                        if let Some(p) = circle(c, 7.5, PathBuilder::fill()) {
                            w.paint_path(p, t.panel2);
                        }
                        let ring = if on {
                            PathBuilder::stroke(px(1.))
                        } else {
                            PathBuilder::stroke(px(1.)).dash_array(&[px(2.), px(2.)])
                        };
                        if let Some(p) = circle(c, 7.5, ring) {
                            w.paint_path(p, col);
                        }
                        if on && let Some(p) = circle(c, 2.5, PathBuilder::fill()) {
                            w.paint_path(p, t.accent);
                        }
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        );
        for (a, z) in self
            .machines
            .iter()
            .filter_map(|m| at(m.col + 1, m.row).map(|n| (m.clone(), n)))
        {
            if live
                && (a.kind == CardKind::This || z.kind == CardKind::This)
                && a.kind != CardKind::Offline
                && z.kind != CardKind::Offline
            {
                let x = (a.col as f32 + 1.) * CW + 0.;
                board = board.child(
                    mono(11., "2 ms")
                        .absolute()
                        .top(px(a.row as f32 * CH + 26.))
                        .left(px(x - 14.))
                        .text_color(t.muted),
                );
            }
        }

        for (i, m) in self.machines.clone().into_iter().enumerate() {
            let payload = Dragged {
                id: m.id,
                name: m.name,
                os: m.os,
                kind: m.kind,
                from_shelf: false,
                t,
            };
            board = board.child(
                div()
                    .id(("card", i))
                    .absolute()
                    .top(px(m.row as f32 * CH + 18.))
                    .left(px(m.col as f32 * CW + 28.))
                    .cursor(CursorStyle::OpenHand)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.selected = m.id;
                        cx.notify();
                    }))
                    .on_drag(payload, |d: &Dragged, _, _, cx| cx.new(|_| d.clone()))
                    .child(card(
                        t,
                        m.kind,
                        m.name,
                        m.os,
                        self.selected == m.id,
                        self.running && self.lead == m.id,
                        t.panel2,
                    )),
            );
        }

        // While something is dragged, free cells light up and a filled cell under the pointer is crossed out.
        if let Some(d) = dragging {
            for r in 0..ROWS {
                for c in 0..COLS {
                    let over = hover == Some((c, r));
                    let x = c as f32 * CW + 28.;
                    let y = r as f32 * CH + 18.;
                    match at(c, r) {
                        None => {
                            board = board.child(
                                div()
                                    .absolute()
                                    .top(px(y))
                                    .left(px(x))
                                    .w(px(144.))
                                    .h(px(82.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .border_1()
                                    .border_color(t.accent)
                                    .when(!over, |e| {
                                        e.border_dashed().child(icon("crosshair", 22., t.accent))
                                    })
                                    .when(over, |e| {
                                        e.bg(t.accent.opacity(0.2))
                                            .child(display(16., d.name).text_color(t.ink))
                                    }),
                            );
                        }
                        Some(m) if d.from_shelf && m.id != d.id => {
                            board = board.child(
                                div()
                                    .absolute()
                                    .top(px(y))
                                    .left(px(x))
                                    .w(px(144.))
                                    .h(px(82.))
                                    .when(over, |e| {
                                        e.child(plate(
                                            Cut::tr(11.),
                                            Some(gpui::black().opacity(0.6)),
                                            None,
                                        ))
                                        .child(
                                            canvas(
                                                |_, _, _| (),
                                                |b, _, w, _| {
                                                    for (p0, p1) in [
                                                        (
                                                            b.origin,
                                                            b.origin
                                                                + point(
                                                                    b.size.width,
                                                                    b.size.height,
                                                                ),
                                                        ),
                                                        (
                                                            b.origin + point(b.size.width, px(0.)),
                                                            b.origin + point(px(0.), b.size.height),
                                                        ),
                                                    ] {
                                                        let mut pb = PathBuilder::stroke(px(2.5));
                                                        pb.move_to(p0);
                                                        pb.line_to(p1);
                                                        if let Ok(p) = pb.build() {
                                                            w.paint_path(p, gpui::white());
                                                        }
                                                    }
                                                },
                                            )
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .size_full(),
                                        )
                                    }),
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
        board
    }

    fn shelf(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().border_1().border_dashed().border_color(t.hair);
        for (i, s) in self.shelf.clone().into_iter().enumerate() {
            let id = s.id;
            let actions = match s.state {
                Found::New => div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .child(
                        button(("ignore", i), t, Variant::Ghost, 28., Cut::NONE, false)
                            .child(icon("close", 16., t.muted))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if let Some(s) = this.shelf.iter_mut().find(|s| s.id == id) {
                                    s.state = Found::Ignored;
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        button(("place", i), t, Variant::Line, 28., Cut::NONE, false)
                            .child(icon("arrow-up", 16., t.ink))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if let Some(cell) = this.first_free() {
                                    let s =
                                        this.shelf.iter().find(|s| s.id == id).cloned().unwrap();
                                    let d = Dragged {
                                        id: s.id,
                                        name: s.name,
                                        os: s.os,
                                        kind: CardKind::Live,
                                        from_shelf: true,
                                        t: Theme::light(),
                                    };
                                    this.drop_on(&d, cell, cx);
                                }
                            })),
                    ),
                Found::Ignored | Found::Placed => div().flex().justify_center().child(
                    button(("restore", i), t, Variant::Ghost, 28., Cut::NONE, false)
                        .child(icon("undo", 16., t.muted))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            let placed = this
                                .shelf
                                .iter()
                                .any(|s| s.id == id && s.state == Found::Placed);
                            if placed {
                                this.machines.retain(|m| m.id != id);
                            }
                            if let Some(s) = this.shelf.iter_mut().find(|s| s.id == id) {
                                s.state = Found::New;
                            }
                            cx.notify();
                        })),
                ),
            };
            let payload = Dragged {
                id: s.id,
                name: s.name,
                os: s.os,
                kind: CardKind::Live,
                from_shelf: true,
                t,
            };
            let mut cardbox = div()
                .id(("shelf", i))
                .child(shelf_card(t, s.state, s.name, s.os));
            if s.state == Found::New {
                cardbox = cardbox
                    .cursor(CursorStyle::OpenHand)
                    .on_drag(payload, |d: &Dragged, _, _, cx| cx.new(|_| d.clone()));
            }
            row = row.child(
                div()
                    .w(px(CW))
                    .py(px(18.))
                    .items_center()
                    .when(i > 0, |d| {
                        d.border_l_1().border_dashed().border_color(t.hair)
                    })
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(cardbox)
                    .child(actions),
            );
        }
        // The shelf has the board's five columns; empty cells keep them.
        for i in self.shelf.len()..COLS {
            row = row.child(div().w(px(CW)).when(i > 0, |d| {
                d.border_l_1().border_dashed().border_color(t.hair)
            }));
        }
        row
    }

    fn inspector(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let sel = self
            .machines
            .iter()
            .find(|m| m.id == self.selected)
            .cloned();
        let name = sel.as_ref().map(|m| m.name).unwrap_or("—");
        let is_this = sel.as_ref().is_some_and(|m| m.kind == CardKind::This);
        let secured = self.running && sel.as_ref().is_some_and(|m| m.kind == CardKind::Live);
        let id = self.selected;
        panel(t, Cut::br(18.), t.ink)
            .w(px(260.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(marks(t, &["tl", "tr", "bl"]))
            .child(display(26., name).relative().text_color(t.ink))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(t.muted)
                    .child(icon(
                        sel.as_ref().map(|m| m.os).unwrap_or("windows"),
                        15.,
                        t.muted,
                    ))
                    .child(mono(12., "192.168.0.21")),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(if secured { t.ink } else { t.muted })
                    .child(icon("lock", 15., t.ink))
                    .child(mono(12., if secured { "TLS 1.3 · ML-KEM" } else { "—" })),
            )
            .child(
                div().relative().flex().pt(px(14.)).child(
                    div().ml_auto().child(
                        button(
                            "rm",
                            t,
                            Variant::Line,
                            44.,
                            Cut::br(9.),
                            is_this || sel.is_none(),
                        )
                        .child(icon("trash", 20., t.ink))
                        .when(!is_this && sel.is_some(), |b| {
                            b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.modal = Some(id);
                                cx.notify();
                            }))
                        }),
                    ),
                ),
            )
    }

    /// The confirm dialog. `live` is the real one over the dim; the sheet's sample has buttons that do nothing.
    fn dialog(
        &mut self,
        t: Theme,
        id: &'static str,
        live: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let name = self
            .machines
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.name)
            .unwrap_or("");
        panel(t, Cut::br(18.), t.ink)
            .w(px(400.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .relative()
                    .flex()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(40.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(t.accent)
                            .child(icon("trash", 20., t.onaccent)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                sans(18., FontWeight::SEMIBOLD, format!("Remove {name}?"))
                                    .text_color(t.ink),
                            )
                            .child(
                                sans(
                                    14.,
                                    FontWeight::NORMAL,
                                    "It goes back to the shelf, where it can be placed again.",
                                )
                                .text_color(t.muted),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        button("cancel", t, Variant::Ghost, 36., Cut::NONE, false)
                            .w_auto()
                            .px(px(16.))
                            .child(sans(14., FontWeight::SEMIBOLD, "Cancel"))
                            .when(live, |b| {
                                b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.modal = None;
                                    cx.notify();
                                }))
                            }),
                    )
                    .child(
                        button("yes", t, Variant::Primary, 36., Cut::br(9.), false)
                            .w_auto()
                            .px(px(16.))
                            .child(sans(14., FontWeight::SEMIBOLD, "Remove").relative())
                            .when(live, |b| {
                                b.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.modal = None;
                                    this.remove(id, cx);
                                }))
                            }),
                    ),
            )
    }

    /// Toasts: what just happened, in one line at the bottom of the window.
    fn toasts(&self, t: Theme) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(10.))
            .child(micro(t, "Toasts · tooltip"))
            .child(toast(t, "close", &["kiosk-02"]))
            .child(toast(t, "trash", &["desk-pc", "→ shelf"]))
            .child(toast(t, "port", &["24800"]))
            .child(tip_plate(t, "Hold to stop"))
            // The three notices. The real one sits over the panel's top right; behind other windows the OS says it
            // instead, in its own banner, with the same words.
            .child(div().h(px(8.)))
            .child(micro(t, "Notices · found, connected, disconnected"))
            .children(
                [
                    (notice::Kind::Found, "pi-zero"),
                    (notice::Kind::Connected, "thinkpad"),
                    (notice::Kind::Disconnected, "desk-pc"),
                ]
                .map(|(kind, name)| {
                    div()
                        .w(px(340.))
                        .h(px(64.))
                        .child(notice::body(t, kind, name, None))
                }),
            )
    }

    /// Everything that floats: samples that stay on the sheet, and buttons that bring up the real thing.
    fn overlays(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let launch = |id: &'static str, glyph: &'static str, label: &'static str| {
            button(id, t, Variant::Line, 36., Cut::NONE, false)
                .w_auto()
                .px(px(12.))
                .gap(px(8.))
                .aria_label(label)
                .child(icon(glyph, 16., t.ink))
                .child(sans(13., FontWeight::SEMIBOLD, label))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(micro(t, "Overlays · samples, and the real ones"))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(32.))
                    // The confirm dialog, as it sits over the dimmed window.
                    .child(
                        div()
                            .id("dialog-sample")
                            .child(self.dialog(t, "desk", false, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(8.))
                                    .child(launch("open-dialog", "trash", "Dialog").on_click(
                                        cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.modal = Some("desk");
                                            cx.notify();
                                        }),
                                    ))
                                    .child(launch("open-toast", "check", "Toast").on_click(
                                        cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.show_toast(
                                                "check",
                                                vec!["air-13".into(), "placed".into()],
                                                cx,
                                            )
                                        }),
                                    ))
                                    .child(launch("open-notice", "nearby", "Notice").on_click(
                                        cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.show_notice(notice::Kind::Found, "pi", "pi-zero", cx)
                                        }),
                                    ))
                                    .child(launch("open-link", "link", "Link").on_click(
                                        cx.listener(|this, _: &ClickEvent, window, cx| {
                                            this.simulate_link(window, cx)
                                        }),
                                    ))
                                    .child(launch("open-os", "info", "OS").on_click(
                                        |_: &ClickEvent, _, _| {
                                            notice::os(notice::Kind::Disconnected, "desk-pc")
                                        },
                                    ))
                                    .child(launch("open-debug", "pulse", "Debug").on_click(
                                        cx.listener(|this, _: &ClickEvent, window, cx| {
                                            this.open_debug(window, cx)
                                        }),
                                    )),
                            )
                            .child(
                                mono(
                                    12.,
                                    "⌘D debug  ⌘N found  ⌘K link  ⌘L other mouse  ⌘R start/stop  ⌘T theme",
                                )
                                .text_color(t.muted),
                            )
                            .child(
                                mono(12., "tray: the same, from the menu bar").text_color(t.muted),
                            ),
                    ),
            )
    }

    fn open_debug(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some(h) = self.debug.take()
            && h.update(cx, |_, window, _| window.remove_window()).is_ok()
        {
            return;
        }
        let t = self.theme(window);
        let display = cx
            .primary_display()
            .map(|d| d.bounds())
            .unwrap_or(Bounds::new(
                point(px(0.), px(0.)),
                size(px(1440.), px(900.)),
            ));
        let bounds = Bounds::new(
            point(
                display.origin.x + display.size.width - px(360.),
                display.origin.y + px(48.),
            ),
            size(px(320.), px(268.)),
        );
        let running = self.running;
        let lead = self.lead_name();
        let task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                kind: WindowKind::PopUp,
                window_background: gpui::WindowBackgroundAppearance::Transparent,
                focus: false,
                is_movable: true,
                is_resizable: false,
                ..Default::default()
            },
            move |window, cx| {
                chrome::borderless(window);
                cx.new(|cx| debug::DebugView::new(t, running, lead, cx))
            },
        );
        // Windows open on the next turn of the loop now; the handle arrives with the task.
        cx.spawn(async move |this, cx| {
            if let Ok(handle) = task.await {
                this.update(cx, |this, _| this.debug = Some(handle)).ok();
            }
        })
        .detach();
    }

    /// A new computer answered on the network. It goes on the shelf, and someone is told: inside the window when the
    /// window is in front, by the operating system when it is behind others, minimised or closed to the tray.
    fn simulate_found(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.shelf.iter().any(|s| s.id == "pi") {
            self.shelf.push(ShelfItem {
                id: "pi",
                name: "pi-zero",
                os: "windows",
                state: Found::New,
            });
        }
        self.tell(window, notice::Kind::Found, "pi", "pi-zero", cx);
        cx.notify();
    }

    /// Stands in for a computer coming and going on the network: thinkpad wakes up, or drops off. Only while sharing,
    /// since a stopped Burrow connects to nothing.
    fn simulate_link(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.running {
            return;
        }
        let Some(m) = self.machines.iter_mut().find(|m| m.id == "thinkpad") else {
            return;
        };
        let kind = if m.kind == CardKind::Offline {
            m.kind = CardKind::Live;
            notice::Kind::Connected
        } else {
            m.kind = CardKind::Offline;
            notice::Kind::Disconnected
        };
        let (id, name) = (m.id, m.name);
        self.tell(window, kind, id, name, cx);
        cx.notify();
    }

    /// Says one of the three things worth saying (see notice.rs): inside the window when it is in front, by the OS
    /// when it is behind others, minimised or closed to the tray. What the user did themselves is never announced.
    fn tell(
        &mut self,
        window: &Window,
        kind: notice::Kind,
        id: &'static str,
        name: &'static str,
        cx: &mut Context<Self>,
    ) {
        if window.is_window_active() {
            self.show_notice(kind, id, name, cx);
        } else {
            notice::os(kind, name);
        }
    }

    fn show_notice(
        &mut self,
        kind: notice::Kind,
        id: &'static str,
        name: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.notice_gen += 1;
        let generation = self.notice_gen;
        self.notice = Some((kind, id, name));
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(4000))
                .await;
            this.update(cx, |this, cx| {
                if this.notice_gen == generation {
                    this.notice = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn rail(&mut self, t: Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let tip = move |text: &'static str| {
            move |_: &mut Window, cx: &mut App| {
                cx.new(|_| TipView {
                    t,
                    text: text.into(),
                })
                .into()
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(8.))
            .border_r_1()
            .border_color(t.hair)
            .children(
                [
                    ("layout", "Desk"),
                    ("settings", "Settings"),
                    ("log", "Log"),
                    ("library", "Library"),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (name, label))| {
                    let on = self.tab == i;
                    div()
                        .id(("tab", i))
                        .relative()
                        .size(px(48.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(on, |d| d.bg(t.panel2))
                        .child(icon(name, 22., if on { t.ink } else { t.muted }))
                        .when(on, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top(px(8.))
                                    .bottom(px(8.))
                                    .w(px(3.))
                                    .bg(t.accent),
                            )
                        })
                        .when(
                            i == 0
                                && self.tab != 0
                                && self.shelf.iter().any(|s| s.state == Found::New),
                            |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top(px(8.))
                                        .right(px(8.))
                                        .size(px(8.))
                                        .bg(t.accent),
                                )
                            },
                        )
                        .tooltip(tip(label))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.tab = i;
                            cx.notify();
                        }))
                }),
            )
    }
}

impl gpui::Focusable for Gallery {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.focus.clone()
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme(window);
        // The hold: 800 ms to flip the power. Letting go early cancels.
        let mut progress = 0.;
        if let Some(h) = self.hold {
            progress = h.elapsed().as_secs_f32() / HOLD.as_secs_f32();
            if progress >= 1. {
                self.running = !self.running;
                self.hold = None;
                progress = 0.;
            } else {
                window.request_animation_frame();
            }
        }
        let show_ring = self.over_power || self.hold.is_some();
        let mouse = self.mouse;
        let holding = self.hold.is_some();

        div()
            .id("root")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .text_color(t.ink)
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                this.mouse = e.position;
                if this.over_power || this.hold.is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.hold = None;
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" && this.modal.is_some() {
                    this.modal = None;
                    cx.notify();
                    return;
                }
                if e.keystroke.key == "t" && !e.keystroke.modifiers.platform {
                    let dark = this.theme(window).ground == Theme::dark().ground;
                    this.dark = Some(!dark);
                    cx.notify();
                }
            }))
            .child(self.toolbar(t, cx))
            .on_action(cx.listener(|this, _: &PassControl, _, cx| {
                // Stands in for someone picking up the other computer's mouse: control goes there. It is not announced:
                // control moves all the time, and the toolbar and the card's cursor mark already show where it is.
                this.lead = if this.lead == "studio" {
                    "desk"
                } else {
                    "studio"
                };
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleRunning, _, cx| {
                this.running = !this.running;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| {
                let dark = this.theme(window).ground == Theme::dark().ground;
                this.dark = Some(!dark);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenDebug, window, cx| this.open_debug(window, cx)))
            .on_action(
                cx.listener(|this, _: &SimulateFound, window, cx| this.simulate_found(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &SimulateLink, window, cx| this.simulate_link(window, cx)),
            )
            .on_drop(cx.listener(|this, _: &Dragged, _, cx| {
                this.hover_cell = None;
                this.dragging = None;
                cx.notify();
            }))
            .when_some(self.toast.clone(), |d, (name, parts)| {
                let parts: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
                d.child(
                    div()
                        .absolute()
                        .bottom(px(56.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(toast(t, name, &parts).with_animation(
                            ("toast", self.toast_gen as usize),
                            Animation::new(Duration::from_millis(180)),
                            |el, k| el.opacity(k).mt(px(8. * (1. - k))),
                        )),
                )
            })
            .when_some(self.modal, |d, id| {
                d.child(
                    div()
                        .id("modal")
                        .occlude()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(plate(FRAME, Some(gpui::black().opacity(0.55)), None))
                        .child(self.dialog(t, id, true, cx)),
                )
            })
            .when(show_ring, |d| {
                // The hold cursor: a ring that fills while the button is held. GPUI cannot hide the pointer, so a crosshair sits in its middle.
                d.child(
                    canvas(
                        |_, _, _| (),
                        move |_, _, w, _| {
                            paint_hold_cursor(w, mouse, t, holding.then_some(progress))
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
            })
    }
}

/// The ring that stands in for the pointer over a hold button; the orange arc fills over HOLD while pressed.
fn paint_hold_cursor(w: &mut Window, c: Point<Pixels>, t: Theme, progress: Option<f32>) {
    if let Some(p) = circle(c, 19., PathBuilder::fill()) {
        w.paint_path(p, t.panel.opacity(0.7));
    }
    if let Some(p) = circle(c, 19., PathBuilder::stroke(px(1.5))) {
        w.paint_path(p, t.ink);
    }
    if let Some(share) = progress
        && let Some(p) = arc(c, 19., share, 4.)
    {
        w.paint_path(p, t.accent);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dark = if args.iter().any(|a| a == "--dark") {
        Some(true)
    } else if args.iter().any(|a| a == "--light") {
        Some(false)
    } else {
        None
    };
    let modal_demo = args.iter().any(|a| a == "--modal");
    let notice_demo = args.iter().any(|a| a == "--notice");
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            assets::load_fonts(cx).expect("fonts");
            cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
            cx.bind_keys([
                KeyBinding::new("cmd-q", Quit, None),
                KeyBinding::new("cmd-r", ToggleRunning, None),
                KeyBinding::new("cmd-t", ToggleTheme, None),
                KeyBinding::new("cmd-d", OpenDebug, None),
                KeyBinding::new("cmd-n", SimulateFound, None),
                KeyBinding::new("cmd-k", SimulateLink, None),
                KeyBinding::new("cmd-l", PassControl, None),
            ]);
            cx.set_menus(vec![
                Menu {
                    name: "Burrow".into(),
                    disabled: false,
                    items: vec![MenuItem::action("Quit Burrow", Quit)],
                },
                Menu {
                    name: "Sharing".into(),
                    disabled: false,
                    items: vec![
                        MenuItem::action("Start / Stop", ToggleRunning),
                        MenuItem::separator(),
                        MenuItem::action("Debug Window", OpenDebug),
                        MenuItem::action("Simulate a New Computer", SimulateFound),
                        MenuItem::action("Simulate thinkpad Coming and Going", SimulateLink),
                        MenuItem::action("Use the Other Mouse", PassControl),
                    ],
                },
                Menu {
                    name: "View".into(),
                    disabled: false,
                    items: vec![MenuItem::action("Light / Dark", ToggleTheme)],
                },
            ]);
            let bounds = Bounds::new(point(px(40.), px(40.)), size(px(1420.), px(800.)));
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    window_background: gpui::WindowBackgroundAppearance::Transparent,
                    ..Default::default()
                },
                move |window, cx| {
                    // No system frame: the chamfered plate drawn by the app is the window, title bar and all.
                    chrome::frameless(window);
                    let view = cx.new(|cx| Gallery {
                        focus: cx.focus_handle(),
                        dark,
                        running: true,
                        hold: None,
                        over_power: false,
                        mouse: point(px(-100.), px(-100.)),
                        relative: false,
                        lock: true,
                        clip: true,
                        port_auto: true,
                        tab: if args.iter().any(|a| a == "--settings") {
                            1
                        } else if args.iter().any(|a| a == "--log") {
                            2
                        } else if args.iter().any(|a| a == "--library") {
                            3
                        } else {
                            0
                        },
                        selected: "desk",
                        machines: vec![
                            Comp {
                                id: "thinkpad",
                                name: "thinkpad",
                                os: "windows",
                                kind: CardKind::Offline,
                                col: 1,
                                row: 1,
                            },
                            Comp {
                                id: "studio",
                                name: "studio-mac",
                                os: "mac",
                                kind: CardKind::This,
                                col: 2,
                                row: 1,
                            },
                            Comp {
                                id: "desk",
                                name: "desk-pc",
                                os: "windows",
                                kind: CardKind::Live,
                                col: 3,
                                row: 1,
                            },
                        ],
                        shelf: vec![
                            ShelfItem {
                                id: "air",
                                name: "air-13",
                                os: "mac",
                                state: Found::New,
                            },
                            ShelfItem {
                                id: "surface",
                                name: "surface-7",
                                os: "windows",
                                state: Found::New,
                            },
                            ShelfItem {
                                id: "kiosk",
                                name: "kiosk-02",
                                os: "windows",
                                state: Found::Ignored,
                            },
                        ],
                        dragging: None,
                        hover_cell: None,
                        toast: modal_demo
                            .then(|| ("check", vec!["air-13".to_string(), "placed".to_string()])),
                        toast_gen: 0,
                        notice: notice_demo.then_some((notice::Kind::Found, "pi", "pi-zero")),
                        notice_gen: 0,
                        modal: modal_demo.then_some("desk"),
                        debug: None,
                        lead: "studio",
                    });
                    let focus = view.read(cx).focus.clone();
                    window.focus(&focus, cx);
                    tray::install(view.downgrade(), cx);
                    view
                },
            )
            .detach();
            cx.activate(true);
            if std::env::args().any(|a| a == "--demo") {
                // Opens the system windows on its own, so they can be checked without pressing anything.
                cx.spawn(async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(800))
                        .await;
                    let _ = cx.update(|cx| {
                        let Some(window) = cx
                            .windows()
                            .into_iter()
                            .find(|w| w.downcast::<Gallery>().is_some())
                        else {
                            return;
                        };
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_action(Box::new(OpenDebug), cx);
                            window.dispatch_action(Box::new(SimulateFound), cx);
                        });
                    });
                })
                .detach();
            }
        });
}
