use std::rc::Rc;

use burrow_domain::{Mark, NetworkId, PlaceId, PlaceName};
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::component::Size;
use saseon::list::ListItem;
use saseon::space::Space;
use saseon::styled::Side;
use saseon::text::Step;
use saseon::theme::{Theme, Tone};
use saseon::{
    ActiveTheme as _, App, ClickEvent, Disableable as _, IconName, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, Role, SharedString, Sizable as _,
    StatefulInteractiveElement as _, Styled as _, StyledExt as _, ThemeStyled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::entities::place::{PlaceMark, networks_text};
use crate::shared::callback::Callback;
use crate::shared::text::heading;

/// The draft's list scrolls past this height.
const LIST_HEIGHT: f32 = 380.;
const MARK_SIZE: f32 = 24.;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PlacesState {
    pub(crate) at: At,
    pub(crate) places: Vec<PlaceRow>,
    /// The mark offered for a new place.
    pub(crate) suggested: Mark,
}

/// Where this computer is.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum At {
    /// Which network it is on is being found out.
    Between,
    /// None for a network that nothing tells from another: it cannot become a place.
    Outside { network: Option<NetworkId> },
    Here {
        name: SharedString,
        mark: Mark,
        network: NetworkId,
    },
}

impl At {
    pub(crate) fn network(&self) -> Option<NetworkId> {
        match self {
            Self::Between => None,
            Self::Outside { network } => *network,
            Self::Here { network, .. } => Some(*network),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct PlaceRow {
    pub(crate) id: PlaceId,
    pub(crate) name: PlaceName,
    pub(crate) mark: Mark,
    pub(crate) networks: usize,
    /// The other computers on its desk, by name.
    pub(crate) computers: SharedString,
    pub(crate) is_here: bool,
}

impl PlacesState {
    pub(crate) fn row(&self, place: PlaceId) -> Option<&PlaceRow> {
        self.places.iter().find(|row| row.id == place)
    }

    /// The marks to choose from for a place that has `own` or none yet: its own, and the shapes no other place has. Once
    /// every shape is taken there is only the number offered.
    pub(crate) fn marks(&self, own: Option<Mark>) -> Vec<Mark> {
        let is_free = |mark: &Mark| !self.places.iter().any(|row| row.mark == *mark);
        let number = own.filter(|own| matches!(own, Mark::Number(_)));
        let mut marks: Vec<Mark> = number
            .into_iter()
            .chain(
                Mark::SHAPES
                    .into_iter()
                    .filter(|mark| own == Some(*mark) || is_free(mark)),
            )
            .collect();
        if marks.is_empty() {
            marks.push(self.suggested);
        }
        marks
    }
}

pub(crate) struct ListActions {
    /// The network opened the wrong place.
    pub(crate) forget_network: Callback<ClickEvent>,
    /// This network is a place, or belongs to one.
    pub(crate) add_network: Callback<ClickEvent>,
    pub(crate) rename: Callback<PlaceId>,
    pub(crate) delete: Callback<PlaceId>,
}

/// The places the user named, under what can be done about the network this computer is on now.
#[derive(IntoElement)]
pub(crate) struct PlaceListView {
    pub(crate) state: PlacesState,
    pub(crate) actions: ListActions,
}

impl RenderOnce for PlaceListView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let PlacesState { at, places, .. } = self.state;
        let ListActions {
            forget_network,
            add_network,
            rename,
            delete,
        } = self.actions;
        let (rename, delete) = (Rc::new(rename), Rc::new(delete));
        // While the network is not known, a place cannot be deleted: it may be the one of this network.
        let can_delete = at != At::Between;
        let none = places.is_empty();
        let rows = places.into_iter().enumerate().map(|(index, row)| {
            place_row(
                index,
                row,
                can_delete,
                Rc::clone(&rename),
                Rc::clone(&delete),
            )
        });
        div()
            .debug_selector(|| "places".to_owned())
            .v_flex()
            .child(
                div()
                    .v_flex()
                    .gap_by(Space::Near)
                    .pad(Space::Inset)
                    .rule(Side::Bottom, Tone::Hair, &theme)
                    .child(
                        heading("places-title", 2, "Places", Step::Title).tone(Tone::Ink, &theme),
                    )
                    .child(words(
                        "places-help",
                        "The desk follows this computer\u{2019}s network.",
                        &theme,
                    ))
                    .child(this_network(&at, forget_network, add_network, &theme)),
            )
            .child(
                div()
                    .id("places-list")
                    .role(Role::Group)
                    .aria_label("Your places")
                    .max_h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .when(none, |list| {
                        list.child(div().pad(Space::Inset).child(words(
                            "places-none",
                            "No saved places.",
                            &theme,
                        )))
                    })
                    .children(rows),
            )
    }
}

fn words(id: &'static str, text: &'static str, theme: &Theme) -> impl IntoElement {
    static_text(
        id,
        text,
        div().step(Step::Body).tone(Tone::Muted, theme).child(text),
    )
}

/// What can be said about the network this computer is on.
fn this_network(
    at: &At,
    forget: Callback<ClickEvent>,
    add: Callback<ClickEvent>,
    theme: &Theme,
) -> impl IntoElement {
    match at {
        At::Between => div().child(words(
            "places-between",
            "Checking the network. Sharing is off.",
            theme,
        )),
        At::Outside { network: None } => div().child(words(
            "places-unknown-network",
            "Burrow cannot tell this network from others, so it cannot be a place.",
            theme,
        )),
        At::Outside { network: Some(_) } => div().child(
            Button::new("place-add-network")
                .label("Add this network to a place\u{2026}")
                .w_full()
                .on_click(move |event, window, cx| add(event, window, cx)),
        ),
        At::Here { .. } => div()
            .flex()
            .items_center()
            .justify_between()
            .gap_by(Space::Near)
            .child(words("places-wrong", "Wrong place?", theme))
            .child(
                Button::new("place-forget-network")
                    .label("Forget this network")
                    .with_size(Size::Small)
                    .on_click(move |event, window, cx| forget(event, window, cx)),
            ),
    }
}

fn place_row(
    index: usize,
    row: PlaceRow,
    can_delete: bool,
    rename: Rc<Callback<PlaceId>>,
    delete: Rc<Callback<PlaceId>>,
) -> impl IntoElement {
    let PlaceRow {
        id,
        name,
        mark,
        networks,
        computers,
        is_here,
    } = row;
    let reach = format!(
        "{}{}",
        if is_here { "Here \u{b7} " } else { "" },
        networks_text(networks)
    );
    let said = format!("{name}, mark {mark}, {reach}, {computers}");
    let line = format!("{reach} \u{b7} {computers}");
    let remove = Button::icon_only(
        ("place-delete", index),
        IconName::Trash,
        SharedString::from(format!("Delete {name}")),
    )
    .danger_ghost()
    .with_size(Size::Small);
    ListItem::new(SharedString::from(format!("place-row-{index}")))
        .title(name.to_string())
        .meta(line)
        .accessibility_label(said)
        .leading(PlaceMark::new(Some(mark), MARK_SIZE))
        .selected(is_here)
        .action(
            Button::new(("place-rename", index))
                .ghost()
                .with_size(Size::Small)
                .label("Rename")
                .accessibility_label(SharedString::from(format!("Rename {name}")))
                .on_click(move |_, window, cx| rename(&id, window, cx)),
        )
        .action(if can_delete {
            remove.on_click(move |_, window, cx| delete(&id, window, cx))
        } else {
            remove.disabled(true)
        })
}
