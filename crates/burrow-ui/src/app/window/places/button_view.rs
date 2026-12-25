use burrow_domain::Mark;
use saseon::button::{Button, ButtonVariants as _};
use saseon::draw::{Cut, plate};
use saseon::label::Label;
use saseon::theme::{DISPLAY, Theme};
use saseon::{
    App, FocusHandle, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, prelude::FluentBuilder as _, px, svg,
};
use saseon::{IconName, Selectable};

use super::list_view::{At, PlacesState};
use crate::entities::place::PlaceMark;

/// The draft's button: 196 by 44, its mark in a box as high as it.
const WIDTH: f32 = 196.;
const HEIGHT: f32 = 44.;
const MARK: f32 = 32.;

/// Where this computer is, in the toolbar of every page: the mark and the name of the place, or that it is outside.
/// Pressing it opens the places.
#[derive(IntoElement)]
pub(crate) struct PlaceButtonView {
    mark: Option<Mark>,
    /// Which network it is on is being found out, so no mark says where it is.
    is_checking: bool,
    line: &'static str,
    name: SharedString,
    says: &'static str,
    focus: Option<FocusHandle>,
    is_selected: bool,
}

impl PlaceButtonView {
    pub(crate) fn new(state: &PlacesState) -> Self {
        let (mark, line, name, says) = match &state.at {
            At::Between => (
                None,
                "CHECKING",
                "New network".into(),
                "Which network this is, is being found out. Sharing is off.",
            ),
            At::Outside { .. } => (
                None,
                "SHARING OFF",
                "Outside".into(),
                "This network belongs to no place, so sharing is off.",
            ),
            At::Here { name, mark, .. } => (
                Some(*mark),
                "PLACE \u{b7} AUTO",
                name.clone(),
                "The network sets the place by itself.",
            ),
        };
        Self {
            mark,
            is_checking: state.at == At::Between,
            line,
            name,
            says,
            focus: None,
            is_selected: false,
        }
    }

    pub(crate) fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

impl Selectable for PlaceButtonView {
    fn selected(mut self, selected: bool) -> Self {
        self.is_selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_selected
    }
}

impl RenderOnce for PlaceButtonView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let is_somewhere = self.mark.is_some();
        let box_ = div()
            .debug_selector(|| "place-mark".to_owned())
            .relative()
            .size(px(HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .map(|box_| {
                if is_somewhere {
                    box_.text_color(theme.onaccent()).child(plate(
                        Cut::top_right(9.),
                        Some(theme.accent()),
                        None,
                    ))
                } else {
                    box_.border_1()
                        .border_dashed()
                        .border_color(theme.ink())
                        .text_color(theme.ink())
                }
            })
            .when(!self.is_checking, |box_| {
                box_.child(PlaceMark::new(self.mark, MARK))
            });
        Button::new("place")
            .ghost()
            .accessibility_label(SharedString::from(format!("Place: {}", self.name)))
            .tooltip(self.says)
            .aria_expanded(self.is_selected)
            .selected(self.is_selected)
            .when_some(self.focus.as_ref(), Button::track_focus)
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .p_0()
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .pr(px(8.))
                    .child(box_)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(Label::micro(self.line).text_color(theme.ink()))
                            .child(
                                div()
                                    .truncate()
                                    .font_family(DISPLAY)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(18.))
                                    .line_height(px(22.))
                                    .text_color(theme.ink())
                                    .child(self.name),
                            ),
                    )
                    .child(
                        svg()
                            .path(IconName::Ellipsis.path())
                            .size(px(16.))
                            .flex_none()
                            .text_color(theme.ink()),
                    ),
            )
    }
}
