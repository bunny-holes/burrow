//! The draft's building blocks. Each takes the theme by value and returns an element the gallery can wire up.
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, IntoElement, ParentElement, Render, SharedString,
    Stateful, Styled, Window, div, prelude::*, px, svg,
};

use crate::draw::{Cut, RingKind, brackets, cross, hatch, plate, ring};
use crate::theme::{DISPLAY, MONO, SANS, Theme};

pub fn icon(name: &str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// A micro label: mono, upper case, muted. GPUI has no letter spacing, so the 0.14em tracking of the web draft is lost.
pub fn micro(t: Theme, text: &str) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.muted)
        .child(text.to_uppercase())
}

pub fn mono(size: f32, text: impl Into<SharedString>) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(size))
        .child(text.into())
}

pub fn display(size: f32, text: impl Into<SharedString>) -> Div {
    div()
        .font_family(DISPLAY)
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(size * 1.1))
        .child(text.into())
}

pub fn sans(size: f32, weight: FontWeight, text: impl Into<SharedString>) -> Div {
    div()
        .font_family(SANS)
        .text_size(px(size))
        .font_weight(weight)
        .child(text.into())
}

/// Crosshair marks on the square corners of a panel.
pub fn marks(t: Theme, at: &[&str]) -> Vec<AnyElement> {
    at.iter()
        .map(|c| match *c {
            "tl" => cross(t.hair, true, true).into_any_element(),
            "tr" => cross(t.hair, true, false).into_any_element(),
            "br" => cross(t.hair, false, false).into_any_element(),
            _ => cross(t.hair, false, true).into_any_element(),
        })
        .collect()
}

/// A panel: 1px hairline, one cut corner, crosshair marks on the square ones.
pub fn panel(t: Theme, cut: Cut, border: Hsla) -> Div {
    div()
        .relative()
        .child(plate(cut, Some(t.panel), Some(border)))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Variant {
    Line,
    Primary,
    Ghost,
}

/// A square button. One sitting in its container's cut corner takes the same cut.
pub fn button(
    id: impl Into<gpui::ElementId>,
    t: Theme,
    v: Variant,
    size: f32,
    cut: Cut,
    disabled: bool,
) -> Stateful<Div> {
    let (fill, border, fg) = match v {
        Variant::Line => (Some(t.panel), Some(t.ink), t.ink),
        Variant::Primary => (Some(t.accent), Some(t.accent), t.onaccent),
        Variant::Ghost => (None, None, t.ink),
    };
    let cut_any = cut.tl + cut.tr + cut.br + cut.bl > 0.;
    let mut d = div()
        .id(id)
        .role(gpui::Role::Button)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .text_color(fg)
        .when(disabled, |d| d.opacity(0.45))
        .when(!disabled, |d| d.cursor_pointer());
    if cut_any {
        // A canvas cannot see the hover, so a second plate in the hover colour fades in over the first.
        d = d.group("cut-button").child(plate(cut, fill, border));
        if !disabled {
            let (hover_fill, hover_border) = match v {
                Variant::Line => (Some(t.panel2), border),
                Variant::Primary => (fill.map(|f| t.hover(f)), border.map(|b| t.hover(b))),
                Variant::Ghost => (None, Some(t.ink)),
            };
            d = d.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .opacity(0.)
                    .group_hover("cut-button", |s| s.opacity(1.))
                    .child(plate(cut, hover_fill, hover_border)),
            );
        }
    } else {
        if let Some(f) = fill {
            d = d.bg(f);
        }
        if let Some(b) = border {
            d = d.border_1().border_color(b);
        } else {
            d = d.border_1().border_color(gpui::transparent_black());
        }
        if !disabled {
            d = match v {
                Variant::Line => d.hover(move |s| s.bg(t.panel2)),
                Variant::Primary => {
                    d.hover(move |s| s.bg(t.hover(t.accent)).border_color(t.hover(t.accent)))
                }
                Variant::Ghost => d.hover(move |s| s.border_color(t.ink)),
            };
        }
    }
    d
}

/// The switch: a 42x22 track, a 12px square knob, orange when on.
pub fn toggle(id: impl Into<gpui::ElementId>, t: Theme, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Switch)
        .aria_toggled(if on {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .relative()
        .flex_none()
        .w(px(42.))
        .h(px(22.))
        .border_1()
        .cursor_pointer()
        .border_color(if on { t.ink } else { t.hair })
        .bg(if on { t.accent } else { t.panel })
        .hover(move |s| {
            if on {
                s.bg(t.hover(t.accent))
            } else {
                s.border_color(t.ink).bg(t.panel2)
            }
        })
        .child(
            div()
                .absolute()
                .top(px(4.))
                .size(px(12.))
                .when(on, |d| d.left(px(25.)).bg(t.onaccent))
                .when(!on, |d| d.left(px(4.)).border_1().border_color(t.hair)),
        )
}

/// An option as a symbol: a square that is dark when on, with an orange corner dot.
pub fn icon_toggle(
    id: impl Into<gpui::ElementId>,
    t: Theme,
    on: bool,
    name: &str,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Switch)
        .aria_label(name.to_string())
        .aria_toggled(if on {
            gpui::Toggled::True
        } else {
            gpui::Toggled::False
        })
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(44.))
        .border_1()
        .cursor_pointer()
        .border_color(if on { t.plate } else { t.hair })
        .bg(if on { t.plate } else { t.panel })
        .hover(move |s| {
            if on {
                s.bg(t.hover(t.plate)).border_color(t.hover(t.plate))
            } else {
                s.border_color(t.ink).bg(t.panel2)
            }
        })
        .child(icon(name, 20., if on { t.onplate } else { t.muted }))
        .when(on, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(3.))
                    .right(px(3.))
                    .size(px(5.))
                    .bg(t.accent),
            )
        })
}

/// The tooltip plate: black, mono, one line. GPUI floats it above everything, so nothing moves.
pub fn tip_plate(t: Theme, text: &str) -> Div {
    div()
        .px(px(8.))
        .py(px(4.))
        .bg(t.plate)
        .text_color(t.onplate)
        .font_family(MONO)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.to_string())
}

pub struct TipView {
    pub t: Theme,
    pub text: SharedString,
}

impl Render for TipView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        tip_plate(self.t, &self.text)
    }
}

pub fn ring_el(t: Theme, kind: RingKind, size: f32) -> impl IntoElement {
    ring(kind, size, t.ink, t.accent)
}

#[derive(Clone, Copy, PartialEq)]
pub enum CardKind {
    This,
    Live,
    Offline,
}

/// A computer on the board: a screen-shaped plate with a cut top-right corner, and a stand underneath.
/// A screen on the board. `lead` puts a cursor in the corner: that computer's own mouse is the one in use.
pub fn card(
    t: Theme,
    kind: CardKind,
    name: &str,
    os: &str,
    selected: bool,
    lead: bool,
    behind: Hsla,
) -> Div {
    let (fill, fg) = match kind {
        CardKind::This => (t.accent, t.onaccent),
        CardKind::Live => (t.panel, t.ink),
        CardKind::Offline => (t.panel, t.muted),
    };
    let cut = Cut::tr(11.);
    div()
        .relative()
        .w(px(144.))
        .h(px(82.))
        .flex_none()
        .text_color(fg)
        .child(plate(cut, Some(fill), None))
        .when(kind == CardKind::Offline, |d| {
            d.child(hatch(t.hair, cut, behind))
        })
        .child(plate(cut, None, Some(t.ink)))
        .child(
            div()
                .absolute()
                .top(px(6.))
                .left(px(8.))
                .opacity(0.8)
                .child(icon(os, 14., fg)),
        )
        .when(lead, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(6.))
                    .right(px(16.))
                    .opacity(0.8)
                    .child(icon("cursor", 14., fg)),
            )
        })
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .pb(px(4.))
                .child(display(17., name.to_string())),
        )
        .child(
            div()
                .absolute()
                .top(px(82.))
                .left(px(71.5))
                .w(px(1.))
                .h(px(9.))
                .bg(t.ink),
        )
        .child(
            div()
                .absolute()
                .top(px(91.))
                .left(px(57.))
                .w(px(30.))
                .h(px(1.))
                .bg(t.ink),
        )
        .when(selected, |d| d.child(brackets(t.accent)))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Found {
    New,
    Ignored,
    Placed,
}

/// A found computer on the shelf, as a card the size of a board cell's plate.
pub fn shelf_card(t: Theme, state: Found, name: &str, os: &str) -> Div {
    let (border, fg, label) = match state {
        Found::New => (t.accent, t.ink, t.ink),
        Found::Ignored => (t.hair, t.hair, t.hair),
        Found::Placed => (t.hair, t.muted, t.muted),
    };
    div()
        .relative()
        .w(px(144.))
        .h(px(82.))
        .flex_none()
        .child(plate(Cut::tr(11.), Some(t.panel), Some(border)))
        .child(
            div()
                .absolute()
                .top(px(6.))
                .left(px(8.))
                .child(icon(os, 14., fg.opacity(0.8))),
        )
        .child(div().absolute().top(px(4.)).right(px(6.)).child(ring(
            if state == Found::New {
                RingKind::New
            } else {
                RingKind::Empty
            },
            14.,
            t.hair,
            t.accent,
        )))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(label)
                .child(display(17., name.to_string())),
        )
}

/// The one popup: a black plate with an orange symbol square and short parts.
pub fn toast(t: Theme, name: &str, parts: &[&str]) -> Div {
    let mut row = div()
        .relative()
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(8.))
        .pl(px(8.))
        .pr(px(20.))
        .text_color(t.onplate)
        .child(plate(Cut::br(9.), Some(t.plate), None))
        .child(
            div()
                .relative()
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .bg(t.accent)
                .child(icon(name, 18., t.onaccent)),
        );
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            row = row.child(
                div()
                    .relative()
                    .w(px(1.))
                    .h(px(16.))
                    .bg(t.onplate.opacity(0.3)),
            );
        }
        row = row.child(mono(14., p.to_string()).relative());
    }
    row
}

pub fn seg_button(
    id: impl Into<gpui::ElementId>,
    t: Theme,
    label: &str,
    on: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::RadioButton)
        .aria_label(label.to_string())
        .aria_selected(on)
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .cursor_pointer()
        .font_family(MONO)
        .text_size(px(12.))
        .bg(if on {
            t.plate
        } else {
            gpui::transparent_black()
        })
        .text_color(if on { t.onplate } else { t.muted })
        .hover(move |s| {
            if on {
                s.bg(t.hover(t.plate))
            } else {
                s.bg(t.panel2).text_color(t.ink)
            }
        })
        .child(label.to_uppercase())
}
