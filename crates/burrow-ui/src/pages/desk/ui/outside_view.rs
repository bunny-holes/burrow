use std::rc::Rc;

use burrow_domain::{ComputerId, DESK_COLUMNS, Mark, Os};
use saseon::a11y::static_text;
use saseon::board::{Piece, PieceVariant, Shelf};
use saseon::button::{Button, ButtonVariants};
use saseon::draw::{live_ring, offline_ring};
use saseon::empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle};
use saseon::space::Space;
use saseon::text::Step;
use saseon::theme::{Theme, Tone};
use saseon::{
    ActiveTheme as _, App, Disableable as _, IntoElement, RenderOnce, Role, Selectable as _,
    SharedString, StyledExt as _, ThemeStyled as _, Window, div, prelude::*, relative,
};

use super::remote_desktop_view::RemoteDesktopSwitch;
use crate::entities::computer::os_icon;
use crate::entities::place::PlaceMark;
use crate::shared::callback::Callback;

/// The board's own shape: five cells by three, four to three each.
const BOARD_ASPECT: f32 = 20. / 9.;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct OutsideState {
    pub(crate) linked: Vec<OutsideCard>,
    pub(crate) silent: Vec<OutsideCard>,
    pub(crate) why: SharedString,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct OutsideCard {
    pub(crate) id: ComputerId,
    pub(crate) name: SharedString,
    pub(crate) os: Os,
    pub(crate) place: Option<(SharedString, Mark)>,
    pub(crate) reach: SharedString,
    pub(crate) selected: bool,
    pub(crate) switch: Option<RemoteDesktopSwitch>,
}

#[derive(IntoElement)]
pub(crate) struct OutsideView {
    pub(crate) state: OutsideState,
    pub(crate) select: Callback<ComputerId>,
    pub(crate) remote: Callback<ComputerId>,
}

impl RenderOnce for OutsideView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let OutsideState {
            linked,
            silent,
            why,
        } = self.state;
        let select = Rc::new(self.select);
        let remote = Rc::new(self.remote);
        let mut board = div()
            .id("outside")
            .debug_selector(|| "outside".to_owned())
            .role(Role::Region)
            .aria_label("Elsewhere")
            .w_full()
            .aspect_ratio(BOARD_ASPECT)
            .v_flex()
            .overflow_y_scroll();
        if linked.is_empty() {
            board = board.child(empty(why));
        } else {
            // Two columns. A second row shares the height, further rows scroll.
            let height = relative(if linked.len() > 2 { 0.5 } else { 1. });
            for pair in linked.chunks(2) {
                let mut row = div().h_flex().flex_none().h(height);
                for card in pair {
                    row = row.child(card.linked(&select, &remote, &theme));
                }
                if pair.len() == 1 {
                    row = row.child(div().flex_1());
                }
                board = board.child(row);
            }
        }
        div().v_flex().gap_by(Space::Inset).child(board).child(
            Shelf::new("silent", DESK_COLUMNS.into())
                .accessibility_label("Not answering")
                .pieces(silent.iter().map(|card| card.piece(false, &select, &theme))),
        )
    }
}

impl OutsideCard {
    fn piece(&self, linked: bool, select: &Rc<Callback<ComputerId>>, theme: &Theme) -> Piece {
        let place = self.place.as_ref().map(|(name, _)| name.as_str());
        let at = place.map_or_else(String::new, |name| format!(", at {name}"));
        let select = Rc::clone(select);
        let id = self.id.clone();
        let card = Piece::new(format!("outside-{}", id.as_str()), self.name.clone())
            .icon(os_icon(self.os))
            .accessibility_label(format!("{}{at}, {}", self.name, self.reach))
            .selected(self.selected)
            .mark(PlaceMark::new(
                self.place.as_ref().map(|(_, mark)| *mark),
                16.,
            ))
            .on_click(move |_, window, cx| select(&id, window, cx));
        let place = place.unwrap_or("No place");
        if linked {
            card.mark(live_ring(16., theme.tone(Tone::Ink)))
                .meta(format!("{place} · {}", self.reach))
        } else {
            card.with_variant(PieceVariant::Offline)
                .mark(offline_ring(14., theme.tone(Tone::Muted)))
                .meta(place.to_owned())
        }
    }

    fn linked(
        &self,
        select: &Rc<Callback<ComputerId>>,
        remote: &Rc<Callback<ComputerId>>,
        theme: &Theme,
    ) -> impl IntoElement + use<> {
        let mut column = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .v_flex()
            .pad(Space::Gap)
            .gap_by(Space::Gap)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.piece(true, select, theme)),
            );
        if let Some(switch) = self.switch {
            let remote = Rc::clone(remote);
            let id = self.id.clone();
            column = column.child(
                Button::new(format!("outside-remote-{}", id.as_str()))
                    .w_full()
                    .when(self.selected, ButtonVariants::primary)
                    .label(switch.label())
                    .accessibility_label(switch.says(&self.name))
                    .disabled(switch == RemoteDesktopSwitch::TurningOn)
                    .on_click(move |_, window, cx| remote(&id, window, cx)),
            );
        } else if self.os != Os::Windows {
            let help = "Remote Desktop opens Windows computers only.";
            column = column.child(static_text(
                format!("outside-help-{}", self.id.as_str()),
                help,
                div().step(Step::Small).tone(Tone::Muted, theme).child(help),
            ));
        }
        column
    }
}

fn empty(why: SharedString) -> impl IntoElement {
    let heading = "No computer can be reached from here";
    Empty::new().h_full().header(
        EmptyHeader::new()
            .media(EmptyMedia::new().child(PlaceMark::new(None, 40.)))
            .title(
                EmptyTitle::new()
                    .accessibility_label(heading)
                    .child(heading),
            )
            .description(
                EmptyDescription::new()
                    .accessibility_label(why.clone())
                    .child(why),
            ),
    )
}
