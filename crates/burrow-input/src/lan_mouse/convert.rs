//! The domain's input and edges, and lan-mouse's. Both ends use Linux evdev codes for keys and buttons, so those pass
//! through as they are; what is left is the shape of the events.

use burrow_domain::{ButtonCode, Edge, Input, KeyCode, Press, ScrollAxis};
use input_capture::{CaptureHandle, Position};
use input_event::scancode::Linux;
use input_event::{Event, KeyboardEvent, PointerEvent};

/// lan-mouse says a key or button is up with 0 and down with 1. A key held down may also be 2, which is the OS's own
/// repeat: this computer's end repeats keys itself, so it is not input.
const UP: u8 = 0;
const DOWN: u8 = 1;

const VERTICAL: u8 = 0;
const HORIZONTAL: u8 = 1;

/// What the user did, as the domain has it. `None` for what the domain has no word for.
pub(super) fn input_of(event: &Event) -> Option<Input> {
    match *event {
        Event::Pointer(PointerEvent::Motion { dx, dy, .. }) => Some(Input::Motion { dx, dy }),
        Event::Pointer(PointerEvent::Button { button, state, .. }) => Some(Input::Button {
            button: ButtonCode::new(button),
            press: press_of(u8::try_from(state).ok()?)?,
        }),
        Event::Pointer(PointerEvent::Axis { axis, value, .. }) => Some(Input::Scroll {
            axis: axis_of(axis)?,
            points: value,
        }),
        Event::Pointer(PointerEvent::AxisDiscrete120 { axis, value }) => Some(Input::Wheel {
            axis: axis_of(axis)?,
            value120: value,
        }),
        Event::Keyboard(KeyboardEvent::Key { key, state, .. }) => Some(Input::Key {
            key: KeyCode::new(key),
            press: press_of(state)?,
        }),
        Event::Keyboard(KeyboardEvent::Modifiers {
            depressed,
            latched,
            locked,
            group,
        }) => Some(Input::Modifiers {
            depressed,
            latched,
            locked,
            group,
        }),
        // Burrow carries the clipboard itself (`burrow-clipboard`), and capture never sends it.
        Event::Clipboard(_) => None,
    }
}

/// `input` as lan-mouse's emulation takes it.
pub(super) fn event_of(input: Input) -> Event {
    match input {
        Input::Motion { dx, dy } => Event::Pointer(PointerEvent::Motion { time: 0, dx, dy }),
        Input::Button { button, press } => Event::Pointer(PointerEvent::Button {
            time: 0,
            button: button.get(),
            state: u32::from(state_of(press)),
        }),
        Input::Scroll { axis, points } => Event::Pointer(PointerEvent::Axis {
            time: 0,
            axis: axis_number(axis),
            value: points,
            // Burrow carries no momentum: the coast after a trackpad flick comes as plain scrolling.
            momentum: false,
        }),
        Input::Wheel { axis, value120 } => Event::Pointer(PointerEvent::AxisDiscrete120 {
            axis: axis_number(axis),
            value: value120,
        }),
        Input::Key { key, press } => Event::Keyboard(KeyboardEvent::Key {
            time: 0,
            key: key.get(),
            state: state_of(press),
        }),
        Input::Modifiers {
            depressed,
            latched,
            locked,
            group,
        } => Event::Keyboard(KeyboardEvent::Modifiers {
            depressed,
            latched,
            locked,
            group,
        }),
    }
}

fn press_of(state: u8) -> Option<Press> {
    match state {
        UP => Some(Press::Up),
        DOWN => Some(Press::Down),
        _ => None,
    }
}

fn state_of(press: Press) -> u8 {
    match press {
        Press::Up => UP,
        Press::Down => DOWN,
    }
}

fn axis_of(axis: u8) -> Option<ScrollAxis> {
    match axis {
        VERTICAL => Some(ScrollAxis::Vertical),
        HORIZONTAL => Some(ScrollAxis::Horizontal),
        _ => None,
    }
}

fn axis_number(axis: ScrollAxis) -> u8 {
    match axis {
        ScrollAxis::Vertical => VERTICAL,
        ScrollAxis::Horizontal => HORIZONTAL,
    }
}

pub(super) fn position_of(edge: Edge) -> Position {
    match edge {
        Edge::Left => Position::Left,
        Edge::Right => Position::Right,
        Edge::Top => Position::Top,
        Edge::Bottom => Position::Bottom,
    }
}

/// lan-mouse numbers what it captures for. Each edge has a number of its own, for as long as the process lives, so a
/// capture event says which edge was crossed.
pub(super) fn handle_of(edge: Edge) -> CaptureHandle {
    match edge {
        Edge::Left => 0,
        Edge::Right => 1,
        Edge::Top => 2,
        Edge::Bottom => 3,
    }
}

/// The keys that take the captured pointer and keyboard back to this computer, the same as lan-mouse's.
pub(super) const RELEASE_KEYS: [Linux; 4] = [
    Linux::KeyLeftCtrl,
    Linux::KeyLeftShift,
    Linux::KeyLeftAlt,
    Linux::KeyLeftMeta,
];

/// The inputs that let go of `held` when capture ends, so no key stays down on the other computer. In the order of the
/// key codes, because the set lan-mouse keeps has none.
pub(super) fn key_ups(held: impl IntoIterator<Item = Linux>) -> Vec<Input> {
    let mut codes: Vec<u32> = held.into_iter().map(|key| key as u32).collect();
    codes.sort_unstable();
    codes
        .into_iter()
        .map(|code| Input::Key {
            key: KeyCode::new(code),
            press: Press::Up,
        })
        .collect()
}

pub(super) fn edge_of(handle: CaptureHandle) -> Option<Edge> {
    match handle {
        0 => Some(Edge::Left),
        1 => Some(Edge::Right),
        2 => Some(Edge::Top),
        3 => Some(Edge::Bottom),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES: [Edge; 4] = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom];

    fn every_input() -> [Input; 9] {
        [
            Input::Motion { dx: 3.5, dy: -1.0 },
            Input::Button {
                button: ButtonCode::LEFT,
                press: Press::Down,
            },
            Input::Button {
                button: ButtonCode::RIGHT,
                press: Press::Up,
            },
            Input::Scroll {
                axis: ScrollAxis::Vertical,
                points: -12.5,
            },
            Input::Scroll {
                axis: ScrollAxis::Horizontal,
                points: 4.0,
            },
            Input::Wheel {
                axis: ScrollAxis::Vertical,
                value120: 120,
            },
            Input::Key {
                key: KeyCode::new(30),
                press: Press::Down,
            },
            Input::Key {
                key: KeyCode::new(30),
                press: Press::Up,
            },
            Input::Modifiers {
                depressed: 0b100_0001,
                latched: 0,
                locked: 0b10,
                group: 1,
            },
        ]
    }

    #[test]
    fn every_input_goes_to_lan_mouse_and_comes_back_as_it_was() {
        for input in every_input() {
            assert_eq!(input_of(&event_of(input)), Some(input), "{input:?}");
        }
    }

    #[test]
    fn a_press_is_state_one_and_a_release_state_zero() {
        let key = |press| {
            event_of(Input::Key {
                key: KeyCode::new(1),
                press,
            })
        };
        let button = |press| {
            event_of(Input::Button {
                button: ButtonCode::MIDDLE,
                press,
            })
        };

        assert_eq!(
            key(Press::Down),
            Event::Keyboard(KeyboardEvent::Key {
                time: 0,
                key: 1,
                state: 1
            })
        );
        assert_eq!(
            key(Press::Up),
            Event::Keyboard(KeyboardEvent::Key {
                time: 0,
                key: 1,
                state: 0
            })
        );
        assert_eq!(
            button(Press::Down),
            Event::Pointer(PointerEvent::Button {
                time: 0,
                button: 0x112,
                state: 1
            })
        );
        assert_eq!(
            button(Press::Up),
            Event::Pointer(PointerEvent::Button {
                time: 0,
                button: 0x112,
                state: 0
            })
        );
    }

    #[test]
    fn the_vertical_axis_is_zero_and_the_horizontal_one() {
        let scroll = |axis| event_of(Input::Scroll { axis, points: 1.0 });
        let wheel = |axis| {
            event_of(Input::Wheel {
                axis,
                value120: 120,
            })
        };

        assert_eq!(
            scroll(ScrollAxis::Vertical),
            Event::Pointer(PointerEvent::Axis {
                time: 0,
                axis: 0,
                value: 1.0,
                momentum: false,
            })
        );
        assert_eq!(
            scroll(ScrollAxis::Horizontal),
            Event::Pointer(PointerEvent::Axis {
                time: 0,
                axis: 1,
                value: 1.0,
                momentum: false,
            })
        );
        assert_eq!(
            wheel(ScrollAxis::Horizontal),
            Event::Pointer(PointerEvent::AxisDiscrete120 {
                axis: 1,
                value: 120
            })
        );
    }

    #[test]
    fn what_the_domain_has_no_word_for_is_left_out() {
        let odd = [
            Event::Pointer(PointerEvent::Axis {
                time: 0,
                axis: 2,
                value: 1.0,
                momentum: false,
            }),
            Event::Pointer(PointerEvent::AxisDiscrete120 {
                axis: 9,
                value: 120,
            }),
            Event::Pointer(PointerEvent::Button {
                time: 0,
                button: 0x110,
                state: 2,
            }),
            Event::Pointer(PointerEvent::Button {
                time: 0,
                button: 0x110,
                state: u32::MAX,
            }),
            // The OS's own repeat of a held key.
            Event::Keyboard(KeyboardEvent::Key {
                time: 0,
                key: 30,
                state: 2,
            }),
        ];

        for event in odd {
            assert_eq!(input_of(&event), None, "{event:?}");
        }
    }

    #[test]
    fn the_time_lan_mouse_stamps_is_not_kept() {
        let stamped = Event::Pointer(PointerEvent::Motion {
            time: 99,
            dx: 1.0,
            dy: 2.0,
        });

        assert_eq!(input_of(&stamped), Some(Input::Motion { dx: 1.0, dy: 2.0 }));
    }

    #[test]
    fn each_edge_is_its_position_and_has_a_number_of_its_own() {
        assert_eq!(position_of(Edge::Left), Position::Left);
        assert_eq!(position_of(Edge::Right), Position::Right);
        assert_eq!(position_of(Edge::Top), Position::Top);
        assert_eq!(position_of(Edge::Bottom), Position::Bottom);
        for edge in EDGES {
            assert_eq!(edge_of(handle_of(edge)), Some(edge));
            assert_eq!(position_of(edge).opposite(), position_of(edge.opposite()));
        }
        let mut numbers: Vec<_> = EDGES.into_iter().map(handle_of).collect();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), EDGES.len());
        assert_eq!(edge_of(4), None);
    }

    #[test]
    fn the_release_keys_are_the_left_control_shift_alt_and_meta() {
        let codes: Vec<u32> = RELEASE_KEYS.into_iter().map(|key| key as u32).collect();

        assert_eq!(codes, [29, 42, 56, 125]);
    }

    #[test]
    fn every_held_key_is_let_go_in_the_order_of_its_code() {
        let held = [Linux::KeyLeftMeta, Linux::KeyA, Linux::KeyLeftCtrl];

        let up = |code| Input::Key {
            key: KeyCode::new(code),
            press: Press::Up,
        };
        assert_eq!(key_ups(held), [up(29), up(30), up(125)]);
    }

    #[test]
    fn nothing_held_lets_go_of_nothing() {
        assert_eq!(key_ups([]), []);
    }
}
