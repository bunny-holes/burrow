//! The button, the list and the form with a test as the core: what the user does reaches it, and nothing else.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use burrow_app::{NamedPlace, State};
use burrow_domain::{Mark, PlaceId, PlaceName, Whereabouts};
use burrow_testkit::build::{at_home, computer, fingerprint, home, network};
use saseon::Theme;
use saseon::test::a11y_tree;
use saseon::theme::{Scheme, ThemeMode};
use saseon::{Modifiers, TestAppContext, VisualTestContext, size};

use super::*;

struct Core {
    places: Entity<PlacesScreen>,
    told: Rc<RefCell<Vec<Msg>>>,
}

impl Core {
    fn show(&self, snapshot: &Snapshot, cx: &mut VisualTestContext) {
        self.places
            .update(cx, |places, cx| places.show(snapshot, cx));
        cx.run_until_parked();
    }

    fn heard(&self, cx: &mut VisualTestContext) -> Vec<Msg> {
        cx.run_until_parked();
        self.told.take()
    }
}

/// A network of no place.
const GUEST: u8 = 9;

fn office() -> NamedPlace {
    NamedPlace {
        id: PlaceId::new(2),
        name: PlaceName::from_typed("Office").expect("a name has letters"),
        mark: Mark::Ears,
        networks: 2,
        computers: vec![computer("pc", "desk-pc")],
    }
}

/// Home and the office are places, and this computer is `at` one of them or outside.
fn snapshot(at: Whereabouts) -> Snapshot {
    let mut snapshot = State::new(computer("studio", "studio-mac"), fingerprint(1)).snapshot();
    snapshot.whereabouts = at;
    snapshot.places = vec![home(), office()];
    snapshot.suggested_mark = Mark::Peak;
    snapshot
}

fn outside() -> Whereabouts {
    Whereabouts::Outside {
        network: Some(network(GUEST)),
    }
}

fn opened(cx: &mut TestAppContext, at: Whereabouts) -> (Core, VisualTestContext) {
    cx.update(|cx| {
        saseon::init(cx);
        cx.set_global(Theme::new(&Scheme::SASEON, ThemeMode::Light));
        cx.set_reduce_motion(true);
    });
    let told = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&told);
    let (places, mut window) = saseon::test::open(cx, |_, cx| {
        PlacesScreen::new(move |msg| heard.borrow_mut().push(msg), cx)
    });
    window.simulate_resize(size(px(900.), px(700.)));
    let core = Core { places, told };
    core.show(&snapshot(at), &mut window);
    (core, window)
}

fn press(window: &mut VisualTestContext, selector: &'static str) {
    let at = window
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
        .center();
    window.simulate_click(at, Modifiers::none());
    pass(window);
}

/// Long enough for a dialog or the list to have come or gone.
fn pass(window: &mut VisualTestContext) {
    window.executor().advance_clock(Duration::from_secs(1));
    window.run_until_parked();
}

fn typed(name: &str) -> PlaceName {
    PlaceName::from_typed(name).expect("a name has letters")
}

#[saseon::test]
fn the_button_says_where_this_computer_is(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, at_home());
    assert!(a11y_tree(&mut window).contains("Button \"Place: Home\""));

    core.show(&snapshot(outside()), &mut window);
    assert!(a11y_tree(&mut window).contains("Button \"Place: Outside\""));

    let between = Whereabouts::Between {
        last: Some(home().id),
    };
    core.show(&snapshot(between), &mut window);
    assert!(a11y_tree(&mut window).contains("Button \"Place: New network\""));
    assert_eq!(core.heard(&mut window), []);
}

#[saseon::test]
fn the_wrong_place_is_forgotten_by_its_network(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, at_home());

    press(&mut window, "place");
    assert!(a11y_tree(&mut window).contains("Office, mark Ears, 2 networks, desk-pc"));
    press(&mut window, "place-forget-network");

    assert_eq!(core.heard(&mut window), [Msg::ForgetNetwork(network(1))]);
    assert_eq!(window.debug_bounds("places"), None, "the list closes");
}

#[saseon::test]
fn a_new_network_becomes_a_place_with_a_name_and_a_mark(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, outside());

    press(&mut window, "place");
    press(&mut window, "place-add-network");
    // Without a name there is nothing to send.
    press(&mut window, "place-send");
    assert_eq!(core.heard(&mut window), []);

    window.simulate_input(" Studio ");
    press(&mut window, "place-mark-Moon");
    press(&mut window, "place-send");

    assert_eq!(
        core.heard(&mut window),
        [Msg::MakePlace {
            network: network(GUEST),
            name: typed("Studio"),
            mark: Mark::Moon,
        }]
    );
    assert_eq!(window.debug_bounds("place-form"), None, "the form closes");
}

#[saseon::test]
fn return_sends_the_form(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, outside());
    core.places
        .clone()
        .update_in(&mut window, |places, window, cx| {
            places.ask_about_this_network(window, cx);
        });
    pass(&mut window);

    window.simulate_input("Studio");
    window.simulate_keystrokes("enter");
    pass(&mut window);

    assert_eq!(
        core.heard(&mut window),
        [Msg::MakePlace {
            network: network(GUEST),
            name: typed("Studio"),
            mark: Mark::Peak,
        }]
    );
}

/// Names are read as one whatever the case of their letters, and no two places have one.
#[saseon::test]
fn a_name_that_is_taken_is_said_and_not_sent(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, outside());
    press(&mut window, "place");
    press(&mut window, "place-add-network");

    window.simulate_input("oFFICE");
    window.run_until_parked();

    assert!(a11y_tree(&mut window).contains("There is already a place named Office."));
    press(&mut window, "place-send");
    assert_eq!(core.heard(&mut window), []);
}

#[saseon::test]
fn a_network_is_added_to_a_place_there_is(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, outside());
    press(&mut window, "place");
    press(&mut window, "place-add-network");

    press(&mut window, "place-existing");
    press(&mut window, "place-send");
    assert_eq!(core.heard(&mut window), [], "none is chosen yet");
    let row = window
        .debug_bounds("place-choice-1")
        .expect("the office is offered")
        .center();
    window.simulate_click(row, Modifiers::none());
    press(&mut window, "place-send");

    assert_eq!(
        core.heard(&mut window),
        [Msg::JoinPlace {
            network: network(GUEST),
            place: office().id,
        }]
    );
}

/// The user may answer for a network this computer has left.
#[saseon::test]
fn a_form_about_a_network_left_since_sends_nothing(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, outside());
    press(&mut window, "place");
    press(&mut window, "place-add-network");
    window.simulate_input("Studio");

    core.show(&snapshot(at_home()), &mut window);

    assert!(a11y_tree(&mut window).contains("The network changed."));
    press(&mut window, "place-send");
    window.simulate_keystrokes("enter");
    assert_eq!(core.heard(&mut window), []);
}

#[saseon::test]
fn a_place_is_renamed_from_the_list(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, at_home());
    press(&mut window, "place");
    press(&mut window, "place-rename-1");

    // Its own name is not one that is taken.
    window.simulate_keystrokes("end");
    window.simulate_input(" 2");
    press(&mut window, "place-send");

    assert_eq!(
        core.heard(&mut window),
        [Msg::RenamePlace {
            place: office().id,
            name: typed("Office 2"),
            mark: Mark::Ears,
        }]
    );
}

#[saseon::test]
fn a_place_is_deleted_only_after_asking(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, at_home());
    press(&mut window, "place");
    press(&mut window, "place-delete-0");
    let asked = a11y_tree(&mut window);
    assert!(asked.contains("Delete this place?"), "{asked}");
    assert!(asked.contains("Sharing here will stop."), "{asked}");
    assert_eq!(core.heard(&mut window), []);

    window.simulate_keystrokes("escape");
    pass(&mut window);
    assert_eq!(core.heard(&mut window), []);

    press(&mut window, "place");
    press(&mut window, "place-delete-1");
    assert!(!a11y_tree(&mut window).contains("Sharing here will stop."));
    window.simulate_keystrokes("enter");
    pass(&mut window);
    assert_eq!(core.heard(&mut window), [Msg::ForgetPlace(office().id)]);
}

/// Which place this network belongs to is not known yet, so none can be deleted.
#[saseon::test]
fn no_place_is_deleted_while_the_network_is_found_out(cx: &mut TestAppContext) {
    let (core, mut window) = opened(cx, Whereabouts::Between { last: None });
    press(&mut window, "place");
    press(&mut window, "place-delete-0");

    assert!(!a11y_tree(&mut window).contains("Delete this place?"));
    assert_eq!(core.heard(&mut window), []);
}
