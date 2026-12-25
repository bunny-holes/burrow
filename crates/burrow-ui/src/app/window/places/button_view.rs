use burrow_domain::Mark;
use saseon::button::{Button, ButtonVariants as _};
use saseon::text::Step;
use saseon::theme::Tone;
use saseon::{
    ActiveTheme as _, App, FocusHandle, IntoElement, ParentElement as _, RenderOnce, Selectable,
    SharedString, Styled as _, ThemeStyled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::list_view::{At, PlacesState};
use crate::entities::place::mark_icon;

/// The most a name takes of the toolbar, so a long one is cut rather than moving the facts.
const NAME_WIDTH: f32 = 160.;

/// Where this computer is, in the toolbar of every page: the mark and the name of the place, or that it is outside.
/// Pressing it opens the places.
#[derive(IntoElement)]
pub(crate) struct PlaceButtonView {
    mark: Option<Mark>,
    /// Which network it is on is being found out, so no mark says where it is.
    is_checking: bool,
    name: SharedString,
    /// What stands after the name while this computer is at no place.
    state: Option<&'static str>,
    says: &'static str,
    focus: Option<FocusHandle>,
    is_selected: bool,
}

impl PlaceButtonView {
    pub(crate) fn new(state: &PlacesState) -> Self {
        let (mark, name, line, says) = match &state.at {
            At::Between => (
                None,
                "New network".into(),
                Some("Checking"),
                "Which network this is, is being found out. Sharing is off.",
            ),
            At::Outside { .. } => (
                None,
                "Outside".into(),
                Some("Sharing off"),
                "This network belongs to no place, so sharing is off.",
            ),
            At::Here { name, mark, .. } => (
                Some(*mark),
                name.clone(),
                None,
                "The network sets the place by itself.",
            ),
        };
        Self {
            mark,
            is_checking: state.at == At::Between,
            name,
            state: line,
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
        let theme = *cx.theme();
        let is_selected = self.is_selected;
        // The button draws its icon in the colour of its words, open or not. A number is one of the words.
        let icon = mark_icon(self.mark).filter(|_| !self.is_checking);
        let number = match self.mark {
            Some(Mark::Number(number)) => Some(number.to_string()),
            _ => None,
        };
        Button::new("place")
            .accessibility_label(SharedString::from(format!("Place: {}", self.name)))
            .tooltip(self.says)
            .aria_expanded(self.is_selected)
            .selected(self.is_selected)
            .ghost()
            .when_some(self.focus.as_ref(), Button::track_focus)
            .dropdown_caret(true)
            .when_some(icon, Button::icon)
            .children(number.map(|number| div().step(Step::Mono).child(number)))
            .child(div().max_w(px(NAME_WIDTH)).truncate().child(self.name))
            .children(self.state.map(|state| {
                div()
                    .step(Step::Small)
                    .when(!is_selected, |line| line.tone(Tone::Muted, &theme))
                    .child(state)
            }))
    }
}
