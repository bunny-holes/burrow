//! The places of this computer over the desk window (#135): the toolbar's button, the list it opens and the form that
//! makes, extends and renames one. Which place this computer is at the network says, and the core decides.

mod api;
mod button_view;
mod form;
mod list_view;

use burrow_app::{Msg, Snapshot};
use burrow_domain::PlaceId;
use saseon::button::ButtonVariant;
use saseon::popover::Popover;
use saseon::space::Space;
use saseon::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use saseon::{IconName, WindowExt as _};

use api::places_state;
pub(crate) use button_view::PlaceButtonView;
pub(crate) use form::PlaceForm;
use form::Purpose;
pub(crate) use list_view::{At, ListActions, PlaceListView, PlaceRow, PlacesState};

#[cfg(test)]
mod tests;

/// The draft's `w-[388px]`.
const LIST_WIDTH: f32 = 388.;

/// The button and what it opens. It draws the last snapshot's places and holds no rule.
pub(crate) struct PlacesScreen {
    state: Option<PlacesState>,
    is_open: bool,
    /// The form over the window, while it is open: it hears where this computer is, since it may have moved on.
    form: Option<Entity<PlaceForm>>,
    button_focus: FocusHandle,
    to_core: std::rc::Rc<dyn Fn(Msg)>,
}

impl PlacesScreen {
    pub(crate) fn new(to_core: impl Fn(Msg) + 'static, cx: &mut Context<Self>) -> Self {
        Self {
            state: None,
            is_open: false,
            form: None,
            button_focus: cx.focus_handle(),
            to_core: std::rc::Rc::new(to_core),
        }
    }

    pub(crate) fn show(&mut self, snapshot: &Snapshot, cx: &mut Context<Self>) {
        let state = places_state(snapshot);
        if self.state.as_ref() == Some(&state) {
            return;
        }
        if let Some(form) = &self.form {
            form.update(cx, |form, cx| form.show(state.clone(), cx));
        }
        self.state = Some(state);
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        cx.notify();
    }

    /// Asks what the network this computer is on is: a new place, or one more network of a place there is. It does nothing
    /// at a place, or on a network that cannot be told from another.
    pub(crate) fn ask_about_this_network(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let network = self.state.as_ref().and_then(|state| match state.at {
            At::Outside { network } => network,
            At::Between | At::Here { .. } => None,
        });
        if let Some(network) = network {
            self.open_form(Purpose::AddNetwork(network), window, cx);
        }
    }

    fn open_form(&mut self, purpose: Purpose, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.state.clone() else {
            return;
        };
        self.close(cx);
        let to_core = std::rc::Rc::clone(&self.to_core);
        let form = cx.new(|cx| PlaceForm::new(purpose, state, to_core, window, cx));
        PlaceForm::open(&form, window, cx);
        self.form = Some(form);
    }

    /// Deleting cannot be undone, so it is asked first.
    fn ask_to_delete(&mut self, place: PlaceId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.state.as_ref().and_then(|state| state.row(place)) else {
            return;
        };
        let detail = delete_detail(row);
        self.close(cx);
        let to_core = std::rc::Rc::clone(&self.to_core);
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let to_core = std::rc::Rc::clone(&to_core);
            dialog
                .icon(IconName::Trash)
                .title("Delete this place?")
                .description(detail.clone())
                .ok_text("Delete place")
                .ok_variant(ButtonVariant::Danger)
                .show_cancel(true)
                .on_ok(move |_, _, _| {
                    to_core(Msg::ForgetPlace(place));
                    true
                })
        });
    }

    fn list(&self, cx: &mut Context<Self>) -> Option<PlaceListView> {
        let state = self.state.clone()?;
        let network = state.at.network();
        Some(PlaceListView {
            state,
            actions: ListActions {
                forget_network: Box::new(cx.listener(move |places, _, _, cx| {
                    if let Some(network) = network {
                        (places.to_core)(Msg::ForgetNetwork(network));
                    }
                    places.close(cx);
                })),
                add_network: Box::new(cx.listener(|places, _, window, cx| {
                    places.ask_about_this_network(window, cx);
                })),
                rename: Box::new(cx.listener(|places, place: &PlaceId, window, cx| {
                    places.open_form(Purpose::Rename(*place), window, cx);
                })),
                delete: Box::new(cx.listener(|places, place: &PlaceId, window, cx| {
                    places.ask_to_delete(*place, window, cx);
                })),
            },
        })
    }
}

/// What deleting a place does, in the words of the draft.
fn delete_detail(row: &PlaceRow) -> SharedString {
    let here = if row.is_here {
        " Sharing here will stop."
    } else {
        ""
    };
    format!(
        "Delete \u{201c}{}\u{201d}, its desk and its saved networks? The computers stay paired.{here}",
        row.name
    )
    .into()
}

impl Render for PlacesScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let places = cx.entity();
        let opening = places.downgrade();
        let button = self
            .state
            .clone()
            .map(|state| PlaceButtonView::new(&state).focus(&self.button_focus));
        div().children(button.map(|button| {
            Popover::new("places")
                .open(self.is_open)
                .on_open_change(move |open, _, cx| {
                    let open = *open;
                    opening
                        .update(cx, |places, cx| {
                            places.is_open = open;
                            cx.notify();
                        })
                        .ok();
                })
                .trigger(button)
                .w(px(LIST_WIDTH))
                .p_0()
                // The list ends over the box's cut corner.
                .pb(px(Space::Near.px()))
                .content(move |_, _, cx| {
                    div().children(places.update(cx, |places, cx| places.list(cx)))
                })
        }))
    }
}
