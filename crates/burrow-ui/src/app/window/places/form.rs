use std::rc::Rc;

use burrow_app::Msg;
use burrow_domain::{Mark, NetworkId, PlaceId, PlaceName};
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _, Toggle, ToggleGroup};
use saseon::input::{Input, InputEvent, InputState};
use saseon::label::Label;
use saseon::radio::{Radio, RadioGroup};
use saseon::theme::{SANS, Theme};
use saseon::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use saseon::{Disableable as _, Selectable as _, WindowExt as _};

use super::list_view::{At, PlacesState};
use crate::entities::place::{PlaceMark, networks_text};
use crate::shared::theme::accent_text;

/// The draft's `w-[480px]`, and the height its fields keep whatever they are.
const WIDTH: f32 = 480.;
const FIELDS_HEIGHT: f32 = 172.;
const MARK_CELL: f32 = 36.;

/// What the form is asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Purpose {
    /// What this network is: a new place, or one more network of a place there is.
    AddNetwork(NetworkId),
    /// Another name or mark for a place.
    Rename(PlaceId),
}

/// The form over the window that names a place. What is typed is its own until it is sent; whether the core takes it, the
/// next snapshot says.
pub(crate) struct PlaceForm {
    purpose: Purpose,
    state: PlacesState,
    name: Entity<InputState>,
    mark: Mark,
    /// The network is added to a place there is, and which one the user chose.
    existing: bool,
    chosen: Option<PlaceId>,
    to_core: Rc<dyn Fn(Msg)>,
    _typed: Subscription,
}

impl PlaceForm {
    pub(super) fn new(
        purpose: Purpose,
        state: PlacesState,
        to_core: Rc<dyn Fn(Msg)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let renamed = match purpose {
            Purpose::Rename(place) => state.row(place).cloned(),
            Purpose::AddNetwork(_) => None,
        };
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Studio"));
        if let Some(row) = &renamed {
            name.update(cx, |name, cx| {
                name.set_value(row.name.to_string(), window, cx);
            });
        }
        let typed = cx.subscribe(&name, |_, _, _: &InputEvent, cx| cx.notify());
        Self {
            purpose,
            mark: renamed.map_or(state.suggested, |row| row.mark),
            state,
            name,
            existing: false,
            chosen: None,
            to_core,
            _typed: typed,
        }
    }

    /// The form as the Library shows it: on a network of no place, with nothing typed.
    #[cfg(debug_assertions)]
    pub(crate) fn sample(
        state: PlacesState,
        existing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let network = state.at.network().expect("the sample is on a network");
        let mut form = Self::new(
            Purpose::AddNetwork(network),
            state,
            Rc::new(|_| {}),
            window,
            cx,
        );
        form.existing = existing;
        form
    }

    /// Opens `form` over the window. Return sends it, once it can be sent.
    pub(super) fn open(form: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let form = form.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let (title, yes) = form.read(cx).words();
            let can_send = form.read(cx).answer(cx).is_some();
            let (confirmed, pressed) = (form.clone(), form.clone());
            dialog
                .title(title)
                .width(WIDTH)
                .focus_on_open(&form.read(cx).name.focus_handle(cx))
                .on_ok(move |_, _, cx| confirmed.read(cx).send(cx))
                .child(form.clone())
                .action(
                    Button::new("place-cancel")
                        .label("Cancel")
                        .ghost()
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .action(
                    Button::new("place-send")
                        .label(yes)
                        .primary()
                        .disabled(!can_send)
                        .on_click(move |_, window, cx| {
                            if pressed.read(cx).send(cx) {
                                window.close_dialog(cx);
                            }
                        }),
                )
        });
    }

    pub(super) fn show(&mut self, state: PlacesState, cx: &mut Context<Self>) {
        self.state = state;
        cx.notify();
    }

    fn words(&self) -> (&'static str, &'static str) {
        match self.purpose {
            Purpose::Rename(_) => ("Rename this place", "Save"),
            Purpose::AddNetwork(_) if self.existing => ("Make this a place?", "Add network"),
            Purpose::AddNetwork(_) => ("Make this a place?", "Make place"),
        }
    }

    /// The question no longer stands: this computer is on another network now, or the place is gone.
    fn is_past(&self) -> bool {
        match self.purpose {
            Purpose::AddNetwork(network) => {
                let here = At::Outside {
                    network: Some(network),
                };
                self.state.at != here
            }
            Purpose::Rename(place) => self.state.row(place).is_none(),
        }
    }

    fn typed_name(&self, cx: &App) -> Option<PlaceName> {
        PlaceName::from_typed(&self.name.read(cx).value())
    }

    /// Another place that has the name typed: names are read as one whatever the case of their letters.
    fn taken(&self, cx: &App) -> Option<&PlaceName> {
        let typed = self.typed_name(cx)?;
        let own = match self.purpose {
            Purpose::Rename(place) => Some(place),
            Purpose::AddNetwork(_) => None,
        };
        self.state
            .places
            .iter()
            .find(|row| Some(row.id) != own && row.name.reads_as(&typed))
            .map(|row| &row.name)
    }

    /// What the form says to the core, or none while something is missing.
    fn answer(&self, cx: &App) -> Option<Msg> {
        if self.is_past() {
            return None;
        }
        if let (Purpose::AddNetwork(network), true) = (self.purpose, self.existing) {
            let place = self.chosen?;
            return Some(Msg::JoinPlace { network, place });
        }
        let name = self.typed_name(cx).filter(|_| self.taken(cx).is_none())?;
        let mark = self.mark;
        Some(match self.purpose {
            Purpose::AddNetwork(network) => Msg::MakePlace {
                network,
                name,
                mark,
            },
            Purpose::Rename(place) => Msg::RenamePlace { place, name, mark },
        })
    }

    /// Sends the answer. Whether there was one, so the form closes.
    fn send(&self, cx: &App) -> bool {
        let answer = self.answer(cx);
        let sent = answer.is_some();
        if let Some(answer) = answer {
            (self.to_core)(answer);
        }
        sent
    }

    /// New place or one there is. Not asked while there is none.
    fn which(&self, cx: &mut Context<Self>) -> Option<ToggleGroup> {
        let asks = matches!(self.purpose, Purpose::AddNetwork(_)) && !self.state.places.is_empty();
        asks.then(|| {
            ToggleGroup::new("place-which")
                .accessibility_label("Add this network to")
                .segmented()
                .single()
                .child(
                    Toggle::new("place-new")
                        .label("New place")
                        .checked(!self.existing),
                )
                .child(
                    Toggle::new("place-existing")
                        .label("Existing place")
                        .checked(self.existing),
                )
                .on_click(cx.listener(|form, on: &Vec<bool>, _, cx| {
                    form.existing = on.get(1).copied().unwrap_or(false);
                    cx.notify();
                }))
        })
    }

    fn existing_places(&self, cx: &mut Context<Self>) -> AnyElement {
        let places = self.state.places.iter();
        let chosen = places.clone().position(|row| Some(row.id) == self.chosen);
        div()
            .id("place-choices")
            .size_full()
            .overflow_y_scroll()
            .child(
                RadioGroup::vertical("place-choose")
                    .accessibility_label("Choose a desk")
                    .selected_index(chosen)
                    .children(places.enumerate().map(|(index, row)| {
                        Radio::new(("place-choice", index)).label(SharedString::from(format!(
                            "{} \u{b7} {}",
                            row.name,
                            networks_text(row.networks)
                        )))
                    }))
                    .on_click(cx.listener(|form, index: &usize, _, cx| {
                        form.chosen = form.state.places.get(*index).map(|row| row.id);
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn name_and_mark(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let own = match self.purpose {
            Purpose::Rename(place) => self.state.row(place).map(|row| row.mark),
            Purpose::AddNetwork(_) => None,
        };
        let taken = self
            .taken(cx)
            .map(|name| SharedString::from(format!("There is already a place named {name}.")));
        div()
            .flex()
            .flex_col()
            .child(Label::micro("NAME").text_color(theme.muted()))
            .child(
                div().mt(px(8.)).child(
                    Input::new(&self.name)
                        .id("place-name")
                        .accessibility_label("Name"),
                ),
            )
            // Kept while empty, so a name that is taken moves nothing.
            .child(
                div()
                    .mt(px(4.))
                    .h(px(20.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(accent_text(theme))
                    .children(taken.map(|taken| {
                        static_text("place-taken", taken.clone(), div().truncate().child(taken))
                    })),
            )
            .child(
                Label::micro(format!("MARK \u{b7} {}", self.mark).to_uppercase())
                    .text_color(theme.muted()),
            )
            .child(div().mt(px(8.)).flex().gap(px(1.)).children(
                self.state.marks(own).into_iter().map(|mark| {
                    Button::new(SharedString::from(format!("place-mark-{mark}")))
                        .ghost()
                        .accessibility_label(SharedString::from(format!("Mark {mark}")))
                        .selected(mark == self.mark)
                        .size(px(MARK_CELL))
                        .p_0()
                        .child(PlaceMark::new(Some(mark), 24.))
                        .on_click(cx.listener(move |form, _, _, cx| {
                            form.mark = mark;
                            cx.notify();
                        }))
                }),
            ))
            .into_any_element()
    }
}

impl Render for PlaceForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let is_past = self.is_past();
        let detail = matches!(self.purpose, Purpose::AddNetwork(_)).then_some(
            "Only add a network you trust. Paired computers here can share your keyboard, mouse and clipboard \
             whenever you return.",
        );
        let fields = if self.existing {
            self.existing_places(cx)
        } else {
            self.name_and_mark(&theme, cx)
        };
        div()
            .debug_selector(|| "place-form".to_owned())
            .flex()
            .flex_col()
            .gap(px(16.))
            .font_family(SANS)
            .text_size(px(15.))
            .line_height(px(22.))
            .text_color(theme.ink())
            .children(detail.map(|detail| static_text("place-detail", detail, div().child(detail))))
            .children(self.which(cx))
            .child(div().h(px(FIELDS_HEIGHT)).child(fields))
            .when(is_past, |form| {
                let past = "The network changed. Close this window and check the place again.";
                form.child(static_text(
                    "place-past",
                    past,
                    div().text_color(accent_text(&theme)).child(past),
                ))
            })
    }
}
