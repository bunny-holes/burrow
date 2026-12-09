//! The debug window: a small always-on-top window of its own, outside the main one.
use std::time::Duration;

use gpui::{
    ClickEvent, ClipboardItem, Context, IntoElement, MouseButton, PathBuilder, Render, Window,
    canvas, div, point, prelude::*, px,
};

use crate::components::{Variant, button, icon, micro, mono};
use crate::draw::{Cut, plate};
use crate::theme::Theme;

const FP: &str = "3F:A1:0C:77:5D:92:E4:18";
const PATTERN: [f32; 12] = [2., 2., 3., 2., 4., 2., 3., 2., 2., 6., 3., 2.];

pub struct DebugView {
    t: Theme,
    running: bool,
    lead: &'static str,
    samples: Vec<f32>,
    tick: usize,
    copied: bool,
}

impl DebugView {
    pub fn new(t: Theme, running: bool, lead: &'static str, cx: &mut Context<Self>) -> Self {
        // Once a second the keep-alive doubles as a latency probe; here it replays a believable pattern.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this
                    .update(cx, |this, cx| {
                        this.tick += 1;
                        this.samples.push(PATTERN[this.tick % PATTERN.len()]);
                        if this.samples.len() > 40 {
                            this.samples.remove(0);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            t,
            running,
            lead,
            samples: (0..40).map(|i| PATTERN[i % PATTERN.len()]).collect(),
            tick: 0,
            copied: false,
        }
    }
}

impl Render for DebugView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.t;
        let last = *self.samples.last().unwrap_or(&0.);
        let samples = self.samples.clone();
        let ctl = if self.running { self.lead } else { "—" };
        let facts = [
            ("tls", "1.3 · X25519MLKEM768"),
            ("port", "24801 auto"),
            ("mdns", "_burrow._tcp"),
            // The layout every computer agreed on at the handshake, and whose hands are on the controls.
            ("rev", "14 · same on all"),
            ("ctl", ctl),
            ("clip", "studio-mac · 12 KB"),
        ];
        // The window is transparent and frameless (see chrome.rs): the plate drawn here is the whole shape.
        div().size_full().child(
            div()
                .size_full()
                .relative()
                .text_color(t.ink)
                .child(plate(Cut::tr(14.), Some(t.panel), Some(t.ink)))
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(36.))
                        .pl(px(12.))
                        .pr(px(4.))
                        .border_b_1()
                        .border_color(t.hair)
                        .group("header")
                        // The band tints while the pointer is on it, to say it can be grabbed. The tint is a plate cut
                        // like the window's corner and 1px inside the border, so neither the chamfer nor the line is lost.
                        .child(
                            div()
                                .absolute()
                                .top(px(1.))
                                .left(px(1.))
                                .right(px(1.))
                                .bottom_0()
                                .opacity(0.)
                                .group_hover("header", |s| s.opacity(1.))
                                .child(plate(Cut::tr(13.6), Some(t.panel2), None)),
                        )
                        // The header is the handle: pressing anywhere on it but the close button moves the window.
                        .child(
                            div()
                                .id("handle")
                                .flex_1()
                                .h_full()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .cursor(gpui::CursorStyle::OpenHand)
                                .on_mouse_down(MouseButton::Left, |_, window, _| {
                                    window.start_window_move()
                                })
                                .child(icon("pulse", 16., t.ink))
                                .child(micro(t, "Debug").text_color(t.ink)),
                        )
                        .child(
                            div().mr(px(10.)).child(
                                button("close", t, Variant::Ghost, 28., Cut::NONE, false)
                                    .aria_label("Close debug window")
                                    .child(icon("close", 16., t.muted))
                                    .on_click(|_: &ClickEvent, window, _| window.remove_window()),
                            ),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .p(px(12.))
                        .child(crate::components::ring_el(
                            t,
                            if self.running {
                                crate::draw::RingKind::Live
                            } else {
                                crate::draw::RingKind::Offline
                            },
                            16.,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .font_family(crate::theme::SANS)
                                .text_size(px(13.))
                                .child("desk-pc"),
                        )
                        .child(
                            canvas(
                                |_, _, _| (),
                                move |b, _, w, _| {
                                    let (wd, h) =
                                        (f32::from(b.size.width), f32::from(b.size.height));
                                    let mut base = PathBuilder::stroke(px(1.));
                                    base.move_to(point(b.origin.x, b.origin.y + px(h - 0.5)));
                                    base.line_to(point(
                                        b.origin.x + px(wd),
                                        b.origin.y + px(h - 0.5),
                                    ));
                                    if let Ok(p) = base.build() {
                                        w.paint_path(p, t.faint);
                                    }
                                    let mut pb = PathBuilder::stroke(px(1.));
                                    for (i, v) in samples.iter().enumerate() {
                                        let x = b.origin.x + px(i as f32 / 39. * wd);
                                        let y = b.origin.y + px(h - v.min(10.) / 10. * h);
                                        if i == 0 {
                                            pb.move_to(point(x, y));
                                        } else {
                                            pb.line_to(point(x, y));
                                        }
                                    }
                                    if let Ok(p) = pb.build() {
                                        w.paint_path(p, t.accent);
                                    }
                                },
                            )
                            .w(px(96.))
                            .h(px(20.)),
                        )
                        .child(
                            mono(
                                12.,
                                if self.running {
                                    format!("{last} ms")
                                } else {
                                    "—".into()
                                },
                            )
                            .w(px(40.))
                            .flex()
                            .justify_end(),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .p(px(12.))
                        .border_t_1()
                        .border_color(t.hair)
                        .children(facts.into_iter().map(|(k, v)| {
                            div()
                                .flex()
                                .gap(px(16.))
                                .child(mono(12., k).w(px(36.)).text_color(t.muted))
                                .child(mono(12., v))
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(16.))
                                .child(mono(12., "fp").w(px(36.)).text_color(t.muted))
                                .child(mono(12., FP))
                                .child(
                                    // The system clipboard: the fingerprint is the one thing here worth pasting elsewhere.
                                    div().ml_auto().child(
                                        button("copy", t, Variant::Ghost, 24., Cut::NONE, false)
                                            .aria_label("Copy fingerprint")
                                            .child(icon(
                                                if self.copied { "check" } else { "copy" },
                                                14.,
                                                if self.copied { t.accent } else { t.muted },
                                            ))
                                            .on_click(cx.listener(
                                                |this, _: &ClickEvent, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(FP.to_string()),
                                                    );
                                                    this.copied = true;
                                                    cx.notify();
                                                    cx.spawn(async move |this, cx| {
                                                        cx.background_executor()
                                                            .timer(Duration::from_millis(1500))
                                                            .await;
                                                        this.update(cx, |this, cx| {
                                                            this.copied = false;
                                                            cx.notify();
                                                        })
                                                        .ok();
                                                    })
                                                    .detach();
                                                },
                                            )),
                                    ),
                                ),
                        ),
                ),
        )
    }
}
