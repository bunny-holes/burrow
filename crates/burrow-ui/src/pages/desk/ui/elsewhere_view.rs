use std::rc::Rc;

use burrow_domain::{ComputerId, Mark, Os};
use saseon::board::{Piece, PieceVariant};
use saseon::button::Button;
use saseon::draw::{live_ring, offline_ring};
use saseon::group_box::GroupBox;
use saseon::list::ListItem;
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::{Theme, Tone};
use saseon::{
    ActiveTheme as _, AnyElement, App, ClickEvent, Disableable as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledExt as _, ThemeStyled as _, Window, div,
};
use saseon::{InteractiveElement as _, a11y::static_text};

use super::remote_desktop_view::RemoteDesktopSwitch;
use crate::entities::computer::os_icon;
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
    Outside {
        can_ask: bool,
        name: SharedString,
        os: Os,
        tailscale: Option<TailscaleState>,
    },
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
    pub(crate) switch: Option<RemoteDesktopSwitch>,
}

pub(crate) struct ElsewhereActions {
    pub(crate) select: Callback<ComputerId>,
    pub(crate) remote: Callback<ComputerId>,
    pub(crate) make_a_place: Callback<ClickEvent>,
}

const MARK_SIZE: f32 = 16.;
const RING_SIZE: f32 = 20.;

#[derive(IntoElement)]
pub(crate) struct ElsewhereView {
    pub(crate) state: ElsewhereState,
    pub(crate) actions: ElsewhereActions,
}

impl RenderOnce for ElsewhereView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let ElsewhereActions {
            select,
            remote,
            make_a_place,
        } = self.actions;
        let (title, body) = match self.state {
            ElsewhereState::Computers { groups, tailscale } => (
                "Elsewhere",
                div()
                    .v_flex()
                    .gap_by(Space::Gap)
                    .child(groups_of(groups, select, remote, &theme))
                    .children(tailscale.map(|tailscale| the_way(tailscale, &theme)))
                    .into_any_element(),
            ),
            ElsewhereState::Outside {
                can_ask,
                name,
                os,
                tailscale,
            } => (
                "Here",
                div()
                    .v_flex()
                    .gap_by(Space::Gap)
                    .child(
                        div().w_full().aspect_ratio(2.5).child(
                            Piece::new("here", name)
                                .icon(os_icon(os))
                                .with_variant(PieceVariant::Accent),
                        ),
                    )
                    .child(here(can_ask, make_a_place))
                    .children(tailscale.map(|tailscale| the_way(tailscale, &theme)))
                    .into_any_element(),
            ),
        };
        GroupBox::new()
            .id("elsewhere")
            .title(title)
            .accessibility_label(title)
            .flex_none()
            .child(body)
    }
}

fn here(can_ask: bool, make_a_place: Callback<ClickEvent>) -> AnyElement {
    let help = "Sharing is off. Add this network to a new or existing place.";
    div()
        .v_flex()
        .gap_by(Space::Near)
        .child(static_text("elsewhere-help", help, div().child(help)))
        .child(
            Button::new("make-a-place")
                .label("Make this a place")
                .disabled(!can_ask)
                .on_click(move |event, window, cx| make_a_place(event, window, cx)),
        )
        .into_any_element()
}

/// How the Tailscale here is, under the computers it leads to, whose list ends with a line.
fn the_way(tailscale: TailscaleState, theme: &Theme) -> impl IntoElement {
    let TailscaleState {
        status,
        note,
        is_on,
    } = tailscale;
    let tone = if is_on { Tone::Muted } else { Tone::Signal };
    let line = div()
        .h_flex()
        .justify_between()
        .step(Step::Strong)
        .child("Tailscale")
        .child(
            div()
                .step(Step::Mono)
                .tone(tone, theme)
                .child(status.clone()),
        );
    div()
        .v_flex()
        .debug_selector(|| "tailscale".to_owned())
        .gap_by(Space::Tight)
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
    remote: Callback<ComputerId>,
    theme: &Theme,
) -> AnyElement {
    if groups.is_empty() {
        let help = "Paired computers that are at another place show here.";
        return static_text(
            "elsewhere-empty",
            help,
            div().step(Step::Small).tone(Tone::Muted, theme).child(help),
        )
        .into_any_element();
    }
    let select = Rc::new(select);
    let remote = Rc::new(remote);
    div()
        .v_flex()
        .gap_by(Space::Gap)
        .children(groups.into_iter().enumerate().map(|(group, far)| {
            let place = far
                .place
                .as_ref()
                .map_or_else(String::new, |(name, _)| format!(", at {name}"));
            let rows = far.computers.into_iter().enumerate().map(|(index, far)| {
                far_row(
                    (group, index),
                    far,
                    &place,
                    Rc::clone(&select),
                    &remote,
                    theme,
                )
            });
            div()
                .v_flex()
                .children(
                    far.place
                        .map(|(name, mark)| place_heading(group, name, mark)),
                )
                .children(rows)
        }))
        .into_any_element()
}

fn place_heading(group: usize, name: SharedString, mark: Mark) -> impl IntoElement {
    div()
        .id(("elsewhere-place", group))
        .role(Role::Heading)
        .aria_level(4)
        .aria_label(name.clone())
        .flex()
        .items_center()
        .gap_by(Space::Near)
        .pad_y(Space::Tight)
        .step(Step::Label)
        .child(PlaceMark::new(Some(mark), MARK_SIZE))
        .child(div().truncate().child(name))
}

fn far_row(
    (group, index): (usize, usize),
    far: FarState,
    at: &str,
    select: Rc<Callback<ComputerId>>,
    remote: &Rc<Callback<ComputerId>>,
    theme: &Theme,
) -> impl IntoElement + use<> {
    let FarState {
        id,
        name,
        is_reached,
        reach,
        is_selected,
        switch,
    } = far;
    let ring = if is_reached {
        live_ring(RING_SIZE, theme.tone(Tone::Ink)).into_any_element()
    } else {
        offline_ring(RING_SIZE, theme.tone(Tone::Muted)).into_any_element()
    };
    let row = ListItem::new(SharedString::from(format!("far-{group}-{index}")))
        .title(name.clone())
        .accessibility_label(format!("{name}{at}, {reach}"))
        .meta(reach)
        .leading(ring)
        .offline(!is_reached)
        .selected(is_selected);
    // Opening a screen leaves the selection alone. The two buttons are siblings.
    let action = switch.map(|switch| {
        let computer = id.clone();
        let remote = Rc::clone(remote);
        switch
            .beside(format!("far-remote-{}", id.as_str()), &name)
            .on_click(move |_, window, cx| remote(&computer, window, cx))
    });
    div()
        .h_flex()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(row.on_click(move |_, window, cx| select(&id, window, cx))),
        )
        .children(action)
}
