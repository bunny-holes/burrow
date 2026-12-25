use burrow_domain::{Mark, NetworkId, PlaceId, PlaceName};
use saseon::a11y::static_text;
use saseon::button::{Button, ButtonVariants as _};
use saseon::component::Size;
use saseon::draw::{Cut, plate};
use saseon::label::Label;
use saseon::theme::{DISPLAY, SANS, Theme};
use saseon::{
    App, ClickEvent, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use saseon::{IconName, Sizable as _};

use crate::entities::place::{PlaceMark, networks_text};
use crate::shared::callback::Callback;

/// The draft's list scrolls past this height.
const LIST_HEIGHT: f32 = 380.;
const MARK_BOX: f32 = 44.;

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
        let theme = *cx.global::<Theme>();
        let PlacesState { at, places, .. } = self.state;
        let ListActions {
            forget_network,
            add_network,
            rename,
            delete,
        } = self.actions;
        let (rename, delete) = (std::rc::Rc::new(rename), std::rc::Rc::new(delete));
        // While the network is not known, a place cannot be deleted: it may be the one of this network.
        let can_delete = at != At::Between;
        div()
            .debug_selector(|| "places".to_owned())
            .flex()
            .flex_col()
            .font_family(SANS)
            .text_color(theme.ink())
            .child(
                div()
                    .p(px(16.))
                    .border_b_1()
                    .border_color(theme.hair())
                    .child(
                        div()
                            .id("places-title")
                            .role(Role::Heading)
                            .aria_level(2)
                            .aria_label("Places")
                            .font_family(DISPLAY)
                            .text_size(px(20.))
                            .line_height(px(25.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Places"),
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
                    .role(Role::List)
                    .aria_label("Your places")
                    .max_h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(8.))
                    .when(places.is_empty(), |list| {
                        list.child(div().p(px(8.)).child(words(
                            "places-none",
                            "No saved places.",
                            &theme,
                        )))
                    })
                    .children(places.into_iter().enumerate().map(|(index, row)| {
                        let (rename, delete) =
                            (std::rc::Rc::clone(&rename), std::rc::Rc::clone(&delete));
                        place_row(index, row, can_delete, rename, delete, &theme)
                    })),
            )
    }
}

fn words(id: &'static str, text: impl Into<SharedString>, theme: &Theme) -> impl IntoElement {
    let text = text.into();
    static_text(
        id,
        text.clone(),
        div()
            .mt(px(4.))
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(theme.muted())
            .child(text),
    )
}

/// What can be said about the network this computer is on.
fn this_network(
    at: &At,
    forget: Callback<ClickEvent>,
    add: Callback<ClickEvent>,
    theme: &Theme,
) -> saseon::AnyElement {
    let row = div().mt(px(12.)).flex().items_center().gap(px(8.));
    match at {
        At::Between => row
            .child(words(
                "places-between",
                "Checking the network. Sharing is off.",
                theme,
            ))
            .into_any_element(),
        At::Outside { network: None } => row
            .child(words(
                "places-unknown-network",
                "Burrow cannot tell this network from others, so it cannot be a place.",
                theme,
            ))
            .into_any_element(),
        At::Outside { network: Some(_) } => row
            .child(
                Button::new("place-add-network")
                    .label("Add this network to a place\u{2026}")
                    .w_full()
                    .on_click(move |event, window, cx| add(event, window, cx)),
            )
            .into_any_element(),
        At::Here { .. } => row
            .justify_between()
            .child(static_text(
                "places-wrong",
                "Wrong place?",
                div().text_size(px(14.)).child("Wrong place?"),
            ))
            .child(
                Button::new("place-forget-network")
                    .label("Forget this network")
                    .on_click(move |event, window, cx| forget(event, window, cx)),
            )
            .into_any_element(),
    }
}

fn place_row(
    index: usize,
    row: PlaceRow,
    can_delete: bool,
    rename: std::rc::Rc<Callback<PlaceId>>,
    delete: std::rc::Rc<Callback<PlaceId>>,
    theme: &Theme,
) -> impl IntoElement {
    let PlaceRow {
        id,
        name,
        mark,
        networks,
        computers,
        is_here,
    } = row;
    let line = format!(
        "{}{}",
        if is_here { "Here \u{b7} " } else { "" },
        networks_text(networks)
    );
    let said = format!("{name}, mark {mark}, {line}, {computers}");
    div()
        .id(("place-row", index))
        .debug_selector(move || format!("place-row-{index}"))
        .role(Role::ListItem)
        .aria_label(SharedString::from(said))
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(84.))
        .py(px(8.))
        .pl(px(8.))
        .pr(px(4.))
        .when(is_here, |row| row.bg(theme.panel2()))
        .child(
            div()
                .relative()
                .size(px(MARK_BOX))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .map(|box_| {
                    let (fill, line, ink) = if is_here {
                        (Some(theme.accent()), None, theme.onaccent())
                    } else {
                        (None, Some(theme.hair()), theme.ink())
                    };
                    box_.text_color(ink)
                        .child(plate(Cut::top_right(9.), fill, line))
                })
                .child(PlaceMark::new(Some(mark), 32.)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Label::micro(line.to_uppercase()).text_color(theme.ink()))
                .child(
                    div()
                        .my(px(2.))
                        .truncate()
                        .font_family(DISPLAY)
                        .text_size(px(17.))
                        .line_height(px(21.25))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.to_string()),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(theme.muted())
                        .child(computers),
                ),
        )
        .child(
            Button::new(("place-rename", index))
                .ghost()
                .with_size(Size::Small)
                .label("Rename")
                .accessibility_label(SharedString::from(format!("Rename {name}")))
                .on_click(move |_, window, cx| rename(&id, window, cx)),
        )
        .child(
            Button::icon_only(
                ("place-delete", index),
                IconName::Trash,
                SharedString::from(format!("Delete {name}")),
            )
            .ghost()
            .with_size(Size::Small)
            .map(|button| {
                if can_delete {
                    button.on_click(move |_, window, cx| delete(&id, window, cx))
                } else {
                    saseon::Disableable::disabled(button, true)
                }
            }),
        )
}
