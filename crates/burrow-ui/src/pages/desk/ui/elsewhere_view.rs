use burrow_domain::{ComputerId, Mark};
use gpui::{
    App, ClickEvent, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use saseon::Disableable as _;
use saseon::a11y::static_text;
use saseon::button::Button;
use saseon::draw::{live_ring, offline_ring};
use saseon::label::Label;
use saseon::space::Space;
use saseon::styled::Side;
use saseon::text::Step;
use saseon::theme::{DISPLAY, MONO, SANS, Theme, Tone};
use saseon::{ThemeStyled as _, h_flex, v_flex};

use super::card_face::brackets;
use crate::entities::place::PlaceMark;
use crate::shared::callback::Callback;

/// The other side of where this computer is: at a place, the paired computers that are not on its desk; outside, what
/// makes this network a place.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum ElsewhereState {
    Computers {
        groups: Vec<FarGroup>,
        /// None where the system does not say how it is.
        tailscale: Option<TailscaleState>,
    },
    /// Whether the network can become a place now: not while it is being found out, or when nothing tells it from others.
    Outside { can_ask: bool },
}

/// The Tailscale on this computer, which is the way to them.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct TailscaleState {
    /// Whether it is on.
    pub(crate) status: SharedString,
    /// What that means for the computers above.
    pub(crate) note: SharedString,
    pub(crate) is_on: bool,
}

/// The computers of one place, under its name.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct FarGroup {
    /// None for those left without a desk when their place was deleted.
    pub(crate) place: Option<(SharedString, Mark)>,
    pub(crate) computers: Vec<FarState>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct FarState {
    pub(crate) id: ComputerId,
    pub(crate) name: SharedString,
    /// Whether it can be reached from here.
    pub(crate) is_reached: bool,
    /// How it is reached, or why it is not.
    pub(crate) reach: SharedString,
    pub(crate) is_selected: bool,
}

pub(crate) struct ElsewhereActions {
    pub(crate) select: Callback<ComputerId>,
    pub(crate) make_a_place: Callback<ClickEvent>,
}

#[derive(IntoElement)]
pub(crate) struct ElsewhereView {
    pub(crate) state: ElsewhereState,
    pub(crate) actions: ElsewhereActions,
}

impl RenderOnce for ElsewhereView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let ElsewhereActions {
            select,
            make_a_place,
        } = self.actions;
        let (title, body) = match self.state {
            ElsewhereState::Computers { groups, tailscale } => (
                "Elsewhere",
                v_flex()
                    .gap_by(Space::Gap)
                    .child(groups_of(groups, select, &theme))
                    .children(tailscale.map(|tailscale| the_way(tailscale, &theme)))
                    .into_any_element(),
            ),
            ElsewhereState::Outside { can_ask } => ("Here", here(can_ask, make_a_place)),
        };
        div()
            .debug_selector(|| "elsewhere".to_owned())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .font_family(SANS)
            .text_color(theme.ink())
            .child(static_text(
                "elsewhere-title",
                title,
                Label::micro(title.to_uppercase()).text_color(theme.ink()),
            ))
            .child(body)
    }
}

fn here(can_ask: bool, make_a_place: Callback<ClickEvent>) -> gpui::AnyElement {
    let help = "Sharing is off. Add this network to a new or existing place.";
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(static_text("elsewhere-help", help, div().child(help)))
        .child(
            Button::new("make-a-place")
                .label("Make this a place")
                .disabled(!can_ask)
                .on_click(move |event, window, cx| make_a_place(event, window, cx)),
        )
        .into_any_element()
}

/// How the Tailscale here is, under the computers it leads to.
fn the_way(tailscale: TailscaleState, theme: &Theme) -> impl IntoElement {
    let TailscaleState {
        status,
        note,
        is_on,
    } = tailscale;
    let tone = if is_on { Tone::Muted } else { Tone::Signal };
    let line = h_flex()
        .justify_between()
        .step(Step::Strong)
        .child("Tailscale")
        .child(
            div()
                .step(Step::Mono)
                .tone(tone, theme)
                .child(status.clone()),
        );
    v_flex()
        .debug_selector(|| "tailscale".to_owned())
        .gap_by(Space::Tight)
        .pad_y(Space::Gap)
        .rule(Side::Top, Tone::Hair, theme)
        .child(static_text(
            "tailscale-status",
            SharedString::from(format!("Tailscale: {status}")),
            line,
        ))
        .child(static_text(
            "tailscale-note",
            note.clone(),
            div().step(Step::Small).tone(Tone::Muted, theme).child(note),
        ))
}

fn groups_of(
    groups: Vec<FarGroup>,
    select: Callback<ComputerId>,
    theme: &Theme,
) -> gpui::AnyElement {
    let select = std::rc::Rc::new(select);
    let theme = *theme;
    div()
        .flex()
        .flex_col()
        .children(groups.into_iter().enumerate().map(|(group, far)| {
            let select = std::rc::Rc::clone(&select);
            let has_no_heading = far.place.is_none() && group > 0;
            div()
                .flex()
                .flex_col()
                .when(has_no_heading, |far| {
                    far.mt(px(8.))
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(theme.hair())
                })
                .children(far.place.map(|(name, mark)| {
                    div()
                        .id(("elsewhere-place", group))
                        .role(Role::Heading)
                        .aria_level(4)
                        .aria_label(name.clone())
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .pt(px(8.))
                        .pb(px(4.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(PlaceMark::new(Some(mark), 18.))
                        .child(div().truncate().child(name))
                }))
                .children(far.computers.into_iter().enumerate().map(|(index, far)| {
                    far_row((group, index), far, std::rc::Rc::clone(&select), &theme)
                }))
        }))
        .into_any_element()
}

fn far_row(
    (group, index): (usize, usize),
    far: FarState,
    select: std::rc::Rc<Callback<ComputerId>>,
    theme: &Theme,
) -> impl IntoElement {
    let FarState {
        id,
        name,
        is_reached,
        reach,
        is_selected,
    } = far;
    let tone = if is_reached {
        theme.ink()
    } else {
        theme.muted()
    };
    let ring = if is_reached {
        live_ring(20., theme.ink()).into_any_element()
    } else {
        offline_ring(20., theme.muted()).into_any_element()
    };
    let hover = theme.panel2();
    div()
        .relative()
        .child(
            div()
                .id(SharedString::from(format!("far-{group}-{index}")))
                .debug_selector(move || format!("far-{group}-{index}"))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{name}, {reach}")))
                .aria_selected(is_selected)
                .tab_index(0)
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(48.))
                .px(px(8.))
                .cursor_pointer()
                .hover(move |row| row.bg(hover))
                .on_click(move |_, window, cx| select(&id, window, cx))
                .child(ring)
                .child(
                    div()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .font_family(DISPLAY)
                                .text_size(px(16.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(tone)
                                .child(name),
                        )
                        .child(
                            div()
                                .truncate()
                                .font_family(MONO)
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(theme.muted())
                                .child(reach),
                        ),
                ),
        )
        .when(is_selected, |row| {
            // The brackets stand 6px outside of what they are around, and the list is clipped at its sides.
            row.child(
                div()
                    .absolute()
                    .inset(px(7.))
                    .child(brackets(theme.accent())),
            )
        })
}
